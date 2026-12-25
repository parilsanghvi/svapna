//! A run whose commit is in memory while its result was lost never writes memory again (T-D3-47), and the ids it drew stay the same.

use svapna_dream::{DreamError, NightEnd, Op, Recovery, Trace};
use svapna_memory::{Action, DeleteReason, Scope};

use crate::build::Files;
use crate::h::log_lines;
use crate::home::pa;
use crate::lab::*;
use crate::night_d::{after_d, night_d};
use crate::rig::{Place, files_at};
use crate::user::*;

/// The night's commit is there, its lines aren't, and nothing says that it was decided.
fn lost(night: Night) -> Place {
    let mut place = Place::begun("lost-result", night);
    let has_lines = !place.night.run().keys().is_empty();
    let step = if has_lines {
        "append ledger.jsonl"
    } else {
        "write runs/R/applied"
    };
    place.w().seam.refuse(step);
    let got = place.commit().expect_err("a full disk");
    assert!(matches!(got, DreamError::Unapplied { .. }), "{got:?}");
    assert_eq!(place.lines_of(place.id()), Vec::<String>::new());
    place.close();
    let result = place
        .home
        .d()
        .join("runs")
        .join(place.id().as_str())
        .join("result.json");
    std::fs::remove_file(result).expect("the result");
    place.open();
    assert_eq!(place.w().recover().expect("recover"), Recovery::Nothing);
    place
}

/// Commits the same decisions again, which adds the ledger's part and nothing else.
#[track_caller]
fn again(what: &str, place: &mut Place, files: &Files, want: &Out) -> Vec<String> {
    place.begin();
    assert!(place.run().resumed(), "{what}: the same run");
    let live = place.home.lab.live();
    let (end, lines) = log_lines(|| place.commit());
    assert_eq!(
        end.unwrap_or_else(|e| panic!("{what}: {e}")),
        // A delete alone has no line, so the second time there is nothing left to do.
        if want.keys().is_empty() {
            NightEnd::Empty
        } else {
            NightEnd::Applied
        },
        "{what}"
    );
    assert_eq!(
        place.home.lab.live(),
        live,
        "{what}: memory isn't written again"
    );
    place.ended(what, files, want);
    lines
}

#[test]
fn t47_the_whole_night_again() {
    let mut place = lost(night_of_the_rows());
    again(
        "NIGHT-D",
        &mut place,
        &after_d(),
        &night_of_the_rows().run(),
    );
}

#[test]
fn t47_again_after_the_user_changed_things() {
    let mut place = lost(night_d());
    let acts: [(Action, Does); 4] = [
        (Action::Edit, |t| edit(t, "PA/nodes/pc000004")),
        (Action::Relink, |t| to_the_top(t, "PA", "pxc00001")),
        (Action::Relink, |t| to_the_top(t, "PA", "pc000007")),
        (Action::Delete, |t| {
            take_out(t, "PA/nodes/pc000006", DeleteReason::UserDeleted);
        }),
    ];
    place.hand().all(&acts);
    let files = acts
        .iter()
        .fold(after_d(), |files, (_, does)| files.with(does));
    assert!(place.hand().files() == files);
    let mut want = night_d().run();
    place.begin();
    let live = place.home.lab.live();
    assert_eq!(place.commit().expect("again"), NightEnd::Applied);
    assert_eq!(place.home.lab.live(), live, "memory isn't written again");
    let keys = place.lines_of(place.id());
    let moved: Vec<_> = keys
        .iter()
        .filter(|key| key.starts_with("placedByUser"))
        .collect();
    assert_eq!(moved.len(), 1, "{keys:?}");
    assert!(moved[0].starts_with("placedByUser:pc000007:"));
    let own: Vec<_> = want.keys().iter().map(|key| (*key).to_owned()).collect();
    for key in &own {
        assert!(keys.contains(key), "{key}: each event of the night");
    }
    assert_eq!(keys.len(), own.len() + 1);
    place.assert_no_line_twice("after the user");
    want.mem.files = files;
    assert!(files_at(&place.home.lab, live) == want.mem.files);
}

fn alone(ops: Vec<Op>) {
    for op in ops {
        let night = Mem::d().night([op]);
        let what = said_of(&night.list[0].op.key());
        let want = night.run();
        assert_eq!(want.applied(), [what.as_str()], "the fixture");
        let mut place = lost(night);
        again(&what, &mut place, &want.mem.files, &want);
    }
}

#[test]
fn t47_what_puts_a_file_in_place_alone() {
    alone(vec![
        bench("PA/pc000005", convention("A new convention")),
        promote("PA/pc000004"),
        learn("PA/pc000002", [typed(9)]),
        unbench("PA/ph000003"),
    ]);
}

#[test]
fn t47_what_takes_a_file_away_alone() {
    alone(vec![
        fade("PA/pc000003"),
        hide("PA/ph000001"),
        demote("PA/pp000001"),
        drop_it("PA/pc000004"),
    ]);
}

fn drop_it(at: &str) -> Op {
    delete(at, DeleteReason::Dropped)
}

/// A commit nobody can judge is on the line: what is there counts as this run's.
#[test]
fn t47_nobody_can_tell() {
    for shape in ["another program's message", "a merge"] {
        let mut place = lost(night_d());
        place.close();
        let (lab, live) = (&place.home.lab, place.home.lab.live());
        let tree = lab.id_at(live, "");
        let odd = if shape == "a merge" {
            let message = b"svapna memory: edit\n\nSvapna-Actor: user\nSvapna-Action: edit\nSvapna-Project: user\n";
            lab.raw_commit(tree, &[live, place.base], message)
        } else {
            lab.raw_commit(tree, &[live], b"hello\n")
        };
        lab.set_live(odd);
        lab.record(Some(odd), None);
        place.open();
        place.begin();
        let (end, lines) = log_lines(|| place.commit());
        assert_eq!(end.expect(shape), NightEnd::Applied, "{shape}");
        assert_eq!(
            place.home.lab.live(),
            odd,
            "{shape}: memory isn't written again"
        );
        place.ended(shape, &after_d(), &night_d().run());
        let said = "nobody can say whether a dream run has written memory";
        let said = lines.iter().filter(|line| line.contains(said)).count();
        assert_eq!(said, 1, "{shape}: {lines:?}");
    }
}

#[test]
fn a_new_index_has_the_same_id_after_a_restart() {
    let mut place = Place::new("own-ids", night_d());
    place.begin_plain();
    place.w().seam.refuse("write runs/R/result.json");
    place.commit().expect_err("a full disk");
    let key = |scope: &Scope| match scope {
        Scope::User => "indexIds:user".to_owned(),
        Scope::Project(id) => format!("indexIds:{id}"),
    };
    let drawn = |place: &Place, scope: &Scope| {
        let stored = place
            .run()
            .stored(Trace::Debates, &key(scope))
            .expect("stored");
        let ids = stored.expect("ids")["ids"]
            .as_array()
            .expect("a list")
            .clone();
        let ids = ids.iter().map(|id| id.as_str().expect("an id").to_owned());
        ids.collect::<Vec<_>>()
    };
    let first = [pa(), Scope::User].map(|scope| drawn(&place, &scope));
    for ids in &first {
        let all: std::collections::BTreeSet<_> = ids.iter().collect();
        assert_eq!(all.len(), 10, "{ids:?}");
    }
    let id_of = |place: &Place| {
        let built = place.program.last();
        let made = built.files.iter().filter_map(|edit| match edit {
            svapna_memory::Change::Put { path, bytes } => {
                let is_index = String::from_utf8_lossy(bytes).contains("title = \"Preferences\"");
                is_index.then(|| path.id().to_string())
            }
            svapna_memory::Change::Remove { .. } => None,
        });
        made.collect::<Vec<_>>()
    };
    let new = id_of(&place);
    assert!(new.len() == 1 && first[0].contains(&new[0]), "{new:?}");
    place.restart();
    place.begin_plain();
    assert!(place.run().resumed());
    let again = [pa(), Scope::User].map(|scope| drawn(&place, &scope));
    assert_eq!(again, first);
    assert_eq!(place.commit().expect("the night"), NightEnd::Applied);
    assert_eq!(id_of(&place), new);
    let files = files_at(&place.home.lab, place.home.lab.live());
    assert!(
        files
            .0
            .contains_key(&crate::build::full(&format!("PA/nodes/{}", new[0])))
    );
}

#[test]
fn a_night_with_nothing_to_write() {
    let mut night = Mem::d().night([]);
    let place = Place::begun("empty-night", night.clone());
    assert_eq!(place.commit().expect("empty"), NightEnd::Empty);
    assert_eq!(place.home.lab.live(), place.base);
    assert_eq!(place.lines_of(place.id()), Vec::<String>::new());
    let meta = &place.home.run_files(place.id())["meta.json"];
    assert!(!meta.contains("\"ended\":null"), "{meta}");

    night.events = vec![strike("pc000001")];
    let place = Place::begun("only-events", night.clone());
    let out = place.applies("only a strike");
    assert_eq!(out.keys(), [format!("strike:pc000001:{TK1}")]);
    assert_eq!(place.home.lab.live(), place.base);

    night = Mem::d().night([learn("PA/pc000002", [typed(9)]), promote("PA/pc000004")]);
    let place = Place::begun("all-wait", night);
    let paths = ["PA/nodes/pc000002", "PA/nodes/pc000004"];
    place.refuse(vec![
        paths.map(|path| ("scripted", crate::rig::at(path))).into(),
    ]);
    let out = place.applies("everything waits");
    assert_eq!(place.home.lab.live(), place.base);
    assert_eq!(
        out.waits(),
        ["AddEvidence pc000002 scripted", "Promote pc000004 scripted"]
    );
    let mut kept: Vec<_> = out
        .mem
        .kept()
        .iter()
        .map(|d| said_of(&d.op.key()))
        .collect();
    kept.sort();
    assert_eq!(kept, ["AddEvidence pc000002", "Promote pc000004"]);
}
