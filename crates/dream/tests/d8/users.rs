//! What the user changed between two nights (T-D8-09).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use svapna_dream::NightEnd;
use svapna_memory::{Action, CommitId, DeleteReason};

use crate::build::{Files, opens};
use crate::lab::*;
use crate::night::{commit, from_outside, lines_of, made_by_svapna, retimed, short};
use crate::night_d::night_d;
use crate::rig::Place;
use crate::user::{Does, edit, restore, take_out, to_the_top};

/// NIGHT-D as last night's run, on a memory of svapna's own.
fn after_a_night(label: &str) -> Place {
    let mut place = made_by_svapna(label, night_d());
    place.begin();
    assert_eq!(commit(&place).expect("last night"), NightEnd::Applied);
    retimed(&mut place, seconds(NIGHT));
    assert_eq!(lines_of(&place.home, "userChanged"), Vec::<Value>::new());
    place
}

/// The `n`th day after NIGHT-D's, at this time in UTC.
fn on(n: usize, clock: &str) -> String {
    let day = 22 + n;
    if day > 31 {
        format!("2027-01-{:02}T{clock}Z", day - 31)
    } else {
        format!("2026-12-{day}T{clock}Z")
    }
}

/// The night of that day, which decides nothing of its own.
fn night(place: &mut Place, n: usize) {
    place.home.fc.set(&on(n, "22:00:00"));
    place.next(|mem| mem.night([]));
    commit(place).expect("the night");
}

fn seconds(text: &str) -> u64 {
    let since = time(text).duration_since(UNIX_EPOCH);
    since.expect("after 1970").as_secs()
}

/// The act of a user, on that day at that time.
fn act(place: &mut Place, now: &str, action: Action, does: Does) -> CommitId {
    place.home.fc.set(now);
    place.hand().does(action, does);
    retimed(place, seconds(now))
}

/// The lines this run wrote.
fn by_run(place: &Place) -> Vec<Value> {
    let mut own = lines_of(&place.home, "userChanged");
    own.retain(|line| line["by"] == place.id().as_str());
    own
}

fn time_of(place: &Place, commit: CommitId) -> SystemTime {
    let args = ["show", "-s", "--format=%ct", &commit.to_string()];
    let text = place.home.lab.hg(&args);
    UNIX_EPOCH + Duration::from_secs(text.trim().parse().expect("seconds"))
}

#[track_caller]
fn assert_lines(what: &str, place: &Place, wanted: &[(CommitId, Value)]) {
    let own = by_run(place);
    assert_eq!(own.len(), wanted.len(), "{what}: {own:?}");
    for (commit, scopes) in wanted {
        let key = json!(format!("userChanged:{commit}"));
        let line = own.iter().find(|line| line["key"] == key).expect(what);
        let event = &line["event"];
        assert_eq!(event.as_object().expect("an event").len(), 3, "{what}");
        assert_eq!(short(&event["scopes"]), *scopes, "{what}");
        let at = event["time"].as_str().expect("a time");
        assert_eq!(
            time(at),
            time_of(place, *commit),
            "{what}: the commit's time"
        );
        assert_ne!(event["time"], line["at"], "{what}: not the night's");
    }
}

/// One act of the user and the scopes of its event; no scope means no event.
type Row = (&'static str, Action, &'static [&'static str], Does);

const PA_ONLY: &[&str] = &["PA"];

const ROWS: [Row; 15] = [
    ("a, edits", Action::Edit, PA_ONLY, |t| {
        edit(t, "PA/nodes/pc000007");
    }),
    ("a, moves to the root", Action::Relink, PA_ONLY, |t| {
        to_the_top(t, "PA", "pc000002");
    }),
    ("a, moves in an index", Action::Relink, PA_ONLY, |t| {
        t.edit("PA/nodes/pxc00001", |node| node.links.reverse());
    }),
    ("a, pins", Action::Pin, PA_ONLY, |t| {
        t.edit("PA/nodes/pc000007", |node| node.pinned = true);
    }),
    ("a, restores", Action::Restore, PA_ONLY, |t| {
        restore(t, "PA", "pg000001", convention("No tabs"));
    }),
    ("b, writes one", Action::Create, PA_ONLY, |t| {
        t.add("PA/nodes/pw000001", crate::lab::by_user("Spaces, not tabs"));
        t.join("PA/root", opens(["pw000001"]));
    }),
    ("b, says that one is wrong", Action::Delete, PA_ONLY, |t| {
        take_out(t, "PA/nodes/pw000001", DeleteReason::UserRejected);
    }),
    ("b, deletes one", Action::Delete, PA_ONLY, |t| {
        take_out(t, "PA/nodes/pg000001", DeleteReason::UserDeleted);
    }),
    ("c", Action::Edit, &["user"], |t| {
        edit(t, "user/nodes/vb000001");
    }),
    ("f", Action::Delete, PA_ONLY, |t| {
        take_out(t, "PA/nodes/pc000004", DeleteReason::UserDeleted);
        fewer(t, "PA/nodes/pc000002");
    }),
    ("g, one", Action::Edit, &[], |t| {
        fewer(t, "PA/nodes/pc000007");
    }),
    ("g, two", Action::Edit, &[], |t| {
        fewer(t, "PA/nodes/pc000001");
        fewer(t, "user/nodes/vb000001");
    }),
    ("on the bench only", Action::Edit, &[], |t| {
        edit(t, "PA/bench/pc000005");
    }),
    ("off the bench", Action::Delete, &[], |t| {
        take_out(t, "PA/bench/pc000005", DeleteReason::UserRejected);
    }),
    ("two scopes in one", Action::Edit, &["PB", "user"], |t| {
        edit(t, "PB/nodes/bc000001");
        edit(t, "user/nodes/vb000001");
    }),
];

/// The memory rests on something else, as after a deleted chat was cleaned out of it.
fn fewer(t: &mut Files, at: &str) {
    t.edit(at, |node| {
        node.evidence = vec![typed(77)];
        node.updated = crate::build::deleted();
    });
}

/// Each row in a home of its own, but for those that need the row before.
fn rows(from: usize, to: usize) {
    let mut place = after_a_night("acts");
    for (n, (what, action, scopes, does)) in (1..).zip(&ROWS[from..to]) {
        let made = act(&mut place, &on(n, "06:10:00"), *action, *does);
        night(&mut place, n);
        let wanted: Vec<_> = (!scopes.is_empty())
            .then(|| (made, json!(scopes)))
            .into_iter()
            .collect();
        assert_lines(what, &place, &wanted);
        let before = lines_of(&place.home, "userChanged");
        place.next(|mem| mem.night([]));
        commit(&place).expect("a second run");
        let after = lines_of(&place.home, "userChanged");
        assert_eq!(after, before, "{what}: once");
    }
}

#[test]
fn t09_a_what_changes_a_live_memory() {
    rows(0, 5);
}

#[test]
fn t09_b_c_f_more_of_it() {
    rows(4, 10);
}

#[test]
fn t09_g_what_no_task_sees() {
    rows(10, 15);
}

#[test]
fn t09_d_and_h_changes_from_outside() {
    let mut place = after_a_night("outside");
    place.home.fc.set(&on(1, "06:10:00"));
    from_outside(&place, "another program", |t| {
        edit(t, "PB/nodes/bc000001");
        edit(t, "PA/nodes/pc000007");
    });
    place.w().accept();
    let accepted = retimed(&mut place, seconds(&on(1, "06:20:00")));
    night(&mut place, 1);
    assert_lines("d", &place, &[(accepted, json!(["PA", "PB"]))]);

    place.home.fc.set(&on(2, "06:10:00"));
    from_outside(&place, "another program", |t| {
        edit(t, "PA/nodes/pc000002");
    });
    place.w().put_back();
    night(&mut place, 2);
    assert_lines("h, puts it back", &place, &[]);
}

#[test]
fn t09_i_two_edits_and_the_day_of_the_dream() {
    let mut place = after_a_night("two-edits");
    // Still in the night's own day, which the next night reads again.
    let late = act(&mut place, &on(0, "22:10:00"), Action::Edit, |t| {
        edit(t, "PA/nodes/pc000007");
    });
    let next = act(&mut place, &on(1, "06:10:00"), Action::Edit, |t| {
        edit(t, "user/nodes/vb000001");
    });
    night(&mut place, 1);
    let wanted = [(late, json!(["PA"])), (next, json!(["user"]))];
    assert_lines("i", &place, &wanted);

    place.home.fc.set(&on(1, "22:10:00"));
    place.next(|mem| mem.night([bench("PA/pq000001", convention("Another one"))]));
    assert_eq!(commit(&place).expect("a dream"), NightEnd::Applied);
    retimed(&mut place, seconds(&on(1, "22:10:00")));
    night(&mut place, 2);
    assert_lines("read again", &place, &[]);
    assert_eq!(lines_of(&place.home, "userChanged").len(), 2);
    place.assert_no_line_twice("i");
}

/// Dreams have never changed this memory, and the user has.
#[test]
fn t09_only_the_user_changed_memory() {
    let mut place = made_by_svapna("only-the-user", Mem::d().night([]));
    let made = act(&mut place, &on(1, "06:10:00"), Action::Edit, |t| {
        edit(t, "PA/nodes/pc000007");
    });
    night(&mut place, 1);
    assert_lines("the user alone", &place, &[(made, json!(["PA"]))]);
}
