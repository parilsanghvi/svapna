//! The first night after dream state was started fresh, with a history the user and other programs made (T-D3-65).

use svapna_dream::{By, Change, Event, NightEnd, Status, approved_hash};
use svapna_memory::Action;

use crate::build::{Files, opens};
use crate::h::{From, NewCommit, put_file};
use crate::lab::*;
use crate::rig::{Place, line};
use crate::user::{diff, take_out};

fn on_the_bench(t: &mut Files, id: &str) {
    t.add(&format!("PA/bench/{id}"), convention(id));
}

/// MEM-D whose bench has one that was live in an earlier commit, one never live, one the user edited, and one hidden and then edited.
fn old_memory() -> Files {
    Mem::d().files.with(|t| {
        for id in ["fc000001", "fc000002"] {
            t.add(&format!("PA/nodes/{id}"), convention(id));
        }
        t.join("PA/nodes/pxc00001", opens(["fc000001", "fc000002"]));
        for id in ["fa000001", "fd000001"] {
            on_the_bench(t, id);
        }
        t.edit("PA/bench/fd000001", |node| {
            node.title.push_str(" mine");
            node.protected = true;
        });
    })
}

fn hide_it(t: &mut Files, id: &str) {
    crate::mem::move_file(t, &format!("PA/nodes/{id}"), &format!("PA/bench/{id}"));
    t.unlink(id);
}

/// The home once the ledger was lost, dream state was started fresh, and a file was added from outside.
fn started_fresh() -> Place {
    let mem = Mem::of(old_memory());
    let mut place = Place::closed("fresh-start", mem.night([]));
    let files = mem.files.with(|t| {
        hide_it(t, "fc000001");
        hide_it(t, "fc000002");
        t.edit("PA/bench/fc000002", |node| {
            node.title.push_str(" mine");
            node.protected = true;
        });
    });
    let changes = diff(&mem.files, &files)
        .into_iter()
        .map(|change| match change {
            svapna_memory::Change::Put { path, bytes } => put_file(path.as_str(), bytes),
            svapna_memory::Change::Remove { path } => crate::h::Change::Remove(path.to_string()),
        });
    let commit = NewCommit::new(From::At(place.base), "hidden", changes.collect());
    let hidden = place.home.lab.import(&[commit])[0];
    place.home.lab.set_live(hidden);
    place.home.lab.record(Some(hidden), None);

    crate::h::put(&place.home.d().join("ledger.jsonl"), "{\"v\":1}\n");
    place.open();
    let Status::Unavailable { reason } = place.w().status() else {
        panic!("a damaged ledger");
    };
    place.w().start_fresh(&reason).expect("a fresh start");
    let ledger = place.home.text("ledger.jsonl");
    assert!(ledger.contains(&hidden.to_string()), "{ledger}");

    let mut files = place.hand().files();
    on_the_bench(&mut files, "fe000001");
    on_the_bench(&mut files, "ff000001");
    let ids = ["fe000001", "ff000001"];
    let changes = ids.map(|id| {
        let path = crate::build::full(&format!("PA/bench/{id}"));
        put_file(path.as_str(), &files.0[&path])
    });
    let commit = NewCommit::new(From::At(hidden), "outside", changes.into());
    let outside = place.home.lab.import(&[commit])[0];
    place.home.lab.set_live(outside);
    let _ = place.w().mem.recheck(Some(crate::h::real_git()));
    place.w().accept();
    let hash = approved_hash(&files.node("PA/bench/ff000001"));
    let node = crate::nodes::id("ff000001");
    let key = "approved:ff000001".to_owned();
    let event = Event::Approved { node, hash };
    let known = place
        .w()
        .change(By::User, |_| vec![Change::Event { key, event }]);
    known.expect("the hash");
    place
}

#[test]
fn t65_the_first_night_after_a_fresh_start() {
    let mut place = started_fresh();
    place.next(|mem| mem.night([]));
    let before = place.mem();
    let out = place.applies("the first night");
    let mut applied = out.applied();
    applied.sort();
    assert_eq!(
        applied,
        [
            "Delete fa000001",
            "Delete pc000004",
            "Delete ph000003",
            "Delete vb000002",
            "Unbench fc000001",
            "Unbench fc000002"
        ],
        "all that was on the bench and never live goes"
    );
    let stone = out.mem.text("PA/tombstones/fa000001");
    assert!(stone.contains("reason = [\"dropped\"]"), "{stone}");
    assert!(out.mem.has("PA/fc000001", "nodes") && out.mem.has("PA/fc000002", "nodes"));
    let node = out.mem.files.node("PA/nodes/fc000002");
    assert_eq!(
        (node.title.as_str(), node.protected),
        ("fc000002 mine", true)
    );
    for at in [
        "PA/bench/fd000001",
        "PA/bench/fe000001",
        "PA/bench/ff000001",
    ] {
        assert_eq!(out.mem.text(at), before.text(at), "{at}");
    }
    let told = out.told();
    assert!(told.contains(&"outside fd000001".to_owned()), "{told:?}");
    assert!(told.contains(&"outside fe000001".to_owned()), "{told:?}");
    let started: Vec<_> = out
        .keys()
        .into_iter()
        .filter(|key| key.starts_with("bench:"))
        .collect();
    assert_eq!(started.len(), 1, "{started:?}");
    assert!(
        started[0].starts_with("bench:ff000001:probation"),
        "{started:?}"
    );
    let live = place.home.lab.live();

    place.restart();
    place.next(|mem| mem.night([]));
    let end = place.commit().expect("the second night");
    assert_ne!(end, NightEnd::Later);
    assert_eq!(place.home.lab.live(), live, "nothing more to do");
    assert_eq!(place.lines_of(place.id()), Vec::<String>::new());
}

/// What the user takes away meanwhile stays away.
#[test]
fn t65_and_the_user_meanwhile() {
    let mut place = started_fresh();
    place.next(|mem| mem.night([]));
    let (hand, done) = (place.hand(), std::sync::atomic::AtomicBool::new(false));
    place.w().seam.on("built", move || {
        if !done.swap(true, std::sync::atomic::Ordering::SeqCst) {
            hand.does(Action::Delete, |t| {
                take_out(
                    t,
                    "PA/bench/fc000001",
                    svapna_memory::DeleteReason::UserRejected,
                );
            });
            hand.does(Action::Edit, |t| crate::user::edit(t, "PA/bench/fa000001"));
        }
    });
    let out = place.applies("rejected meanwhile");
    assert!(!out.mem.has("PA/fc000001", "nodes") && !out.mem.has("PA/fc000001", "bench"));
    assert!(out.mem.has("PA/fc000002", "nodes"));
    let node = out.mem.files.node("PA/bench/fa000001");
    assert_eq!(
        node.title, "fa000001 mine",
        "what the user just edited isn't dropped"
    );
    assert_eq!(line(&place.home.lab)[0].id, place.home.lab.live());
}
