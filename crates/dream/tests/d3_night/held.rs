//! Memory is on hold or can't be used when the night wants it (T-D3-42).

use std::sync::atomic::{AtomicUsize, Ordering};

use svapna_dream::DreamError;
use svapna_memory::{CommitId, MemoryError, StateName};

use crate::h::{From, NewCommit, put};
use crate::lab::*;
use crate::rig::{Place, at, line};
use crate::user::night_of_the_rows;

/// When memory goes away.
#[derive(Debug, Clone, Copy, PartialEq)]
enum When {
    /// Before the night is worked out.
    First,
    /// Once it is built, before memory is asked to take it.
    AtTheLock,
    /// After the checker refused a part.
    BetweenRounds,
}

const ALL: [When; 3] = [When::First, When::AtTheLock, When::BetweenRounds];

/// Another program's commit that rewrites `pc000002`.
fn outside(place: &Place) -> CommitId {
    let mut files = Mem::d().files;
    files.edit("PA/nodes/pc000002", |node| {
        "From outside.\n".clone_into(&mut node.body);
    });
    let bytes = files.0[&crate::build::full("PA/nodes/pc000002")].clone();
    let change = crate::h::put_file(&at("PA/nodes/pc000002"), bytes);
    let commit = NewCommit::new(From::At(place.base), "outside", vec![change]);
    place.home.lab.import(&[commit])[0]
}

/// Puts these bytes in one of memory's files at this moment.
fn put_at(place: &Place, when: When, path: std::path::PathBuf, text: String) {
    let build = match when {
        When::First => {
            put(&path, text);
            let status = place.w().mem.recheck(Some(crate::h::real_git()));
            assert_ne!(status.state, StateName::Ok);
            return;
        }
        When::AtTheLock => 1,
        When::BetweenRounds => {
            place.refuse(vec![vec![("scripted", at("PA/nodes/pc000004"))]]);
            2
        }
    };
    let seen = AtomicUsize::new(0);
    place.w().seam.on("built", move || {
        if seen.fetch_add(1, Ordering::SeqCst) + 1 == build {
            put(&path, &text);
        }
    });
}

/// Tries the night, which must stop with this and leave everything as it was.
fn stops(what: &str, place: &Place, is: impl Fn(&MemoryError) -> bool) {
    let error = place.commit().expect_err(what);
    // Git can't be asked anything while the planted file is there.
    let _ = std::fs::remove_file(place.home.lab.planted());
    let DreamError::Memory(inner) = &error else {
        panic!("{what}: {error:?}");
    };
    assert!(is(inner), "{what}: {error:?}");
    place.assert_nothing(what);
    place.w().seam.drop_acts();
    place.refuse_nothing();
}

#[test]
fn t42_on_hold_and_put_back() {
    for when in ALL {
        let what = format!("held, {when:?}");
        let place = Place::begun("held", night_of_the_rows());
        let commit = outside(&place);
        let live = place.home.lab.live_file();
        put_at(&place, when, live, format!("{commit}\n"));
        stops(&what, &place, |error| {
            matches!(error, MemoryError::Held { .. })
        });
        assert_eq!(
            place.home.lab.live(),
            commit,
            "{what}: memory stays as it was found"
        );
        place.w().put_back();
        let out = place.applies(&what);
        assert_eq!(out.applied().len(), 8, "{what}");
        assert!(out.mem.files == crate::night_d::after_d(), "{what}");
    }
}

#[test]
fn t42_on_hold_and_accepted() {
    let place = Place::begun("accepted", night_of_the_rows());
    let commit = outside(&place);
    let live = place.home.lab.live_file();
    put_at(&place, When::AtTheLock, live, format!("{commit}\n"));
    stops("held", &place, |error| {
        matches!(error, MemoryError::Held { .. })
    });
    place.w().accept();
    let out = place.applies("accepted");
    assert_eq!(out.applied().len(), 7);
    assert!(!out.applied().contains(&"AddEvidence pc000002".to_owned()));
    let text = out.mem.text("PA/nodes/pc000002");
    assert!(text.ends_with("From outside.\n"), "{text}");
    assert!(!out.has_key("source:pc000002"));
}

#[test]
fn t42_unavailable_and_back() {
    for when in ALL {
        let what = format!("unavailable, {when:?}");
        let mut place = Place::begun("unavailable", night_of_the_rows());
        let planted = place.home.lab.planted();
        put_at(&place, when, planted, "elsewhere\n".to_owned());
        let is = |error: &MemoryError| matches!(error, MemoryError::Unavailable { .. });
        stops(&what, &place, is);
        assert_eq!(place.home.lab.live(), place.base, "{what}");
        place.restart();
        place.begin();
        assert!(place.run().resumed(), "{what}: the same run");
        let out = place.applies(&what);
        assert_eq!(out.applied().len(), 8, "{what}");
        assert!(out.mem.files == crate::night_d::after_d(), "{what}");
    }
}

#[test]
fn t42_git_is_missing() {
    let mut place = Place::begun("no-git", night_of_the_rows());
    place.close();
    let before = place.home.files();
    place.open_no_git();
    let got = place.w().begin(svapna_dream::Trigger::Schedule);
    let error = got.map(|_| ()).expect_err("no git");
    let is_missing = matches!(error, DreamError::Memory(MemoryError::Unavailable { .. }));
    assert!(is_missing, "{error:?}");
    assert_eq!(place.home.files(), before);
    assert_eq!(place.home.lab.live(), place.base);
    place.restart();
    place.begin();
    assert!(place.run().resumed(), "the same run");
    let out = place.applies("git is there again");
    assert_eq!(out.applied().len(), 8);
}

#[test]
fn t42_memory_started_fresh() {
    let place = Place::begun("fresh-memory", night_of_the_rows());
    let planted = place.home.lab.planted();
    put_at(&place, When::AtTheLock, planted, "elsewhere\n".to_owned());
    let is = |error: &MemoryError| matches!(error, MemoryError::Unavailable { .. });
    stops("before it", &place, is);
    place.w().mem.start_fresh().expect("a fresh memory");
    let out = place.applies("a fresh memory");
    assert_eq!(out.applied(), ["Bench pc000005"]);
    assert!(out.mem.has("PA/pc000005", "bench"));
    let bodies = out
        .mem
        .files
        .0
        .keys()
        .filter(|path| path.id().as_str() != "root");
    assert_eq!(bodies.count(), 1, "nothing of the old memory comes back");
    let line = line(&place.home.lab);
    let dreams = line.iter().filter(|c| c.message.contains("Actor: dream"));
    assert_eq!(dreams.count(), 1);
}
