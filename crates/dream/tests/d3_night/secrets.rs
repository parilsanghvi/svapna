//! The list of secret values can't be read, or grows while the night is on (T-D3-43).

use std::sync::atomic::{AtomicBool, Ordering};

use svapna_dream::DreamError;
use svapna_memory::RedactionValues;

use crate::h::log_lines;
use crate::lab::Out;
use crate::refused::{VALUE, known_values, with_a_secret};
use crate::rig::Place;
use crate::user::{night_of_the_rows, row_of};

fn listing(place: &Place, values: Vec<Option<RedactionValues>>) {
    *place.program.values.lock().expect("values") = values;
}

/// The user writes once, after the first build.
fn with_an_edit(place: &Place) {
    let (hand, done) = (place.hand(), AtomicBool::new(false));
    place.w().seam.on("built", move || {
        if !done.swap(true, Ordering::SeqCst) {
            hand.all(row_of("n").acts);
        }
    });
}

#[test]
fn t43_the_list_cannot_be_read() {
    let some = || Some(RedactionValues::default());
    for (what, values, edited) in [
        ("at the first build", vec![None], false),
        ("at the second", vec![some(), None], true),
    ] {
        let place = Place::begun("no-list", night_of_the_rows());
        if edited {
            with_an_edit(&place);
        }
        listing(&place, values);
        let objects = place.objects();
        let (end, lines) = log_lines(|| place.commit());
        let error = end.expect_err(what);
        assert!(
            matches!(error, DreamError::SecretsUnavailable),
            "{what}: {error:?}"
        );
        assert!(!lines.iter().any(|line| line.contains(VALUE)), "{what}");
        place.assert_nothing(what);
        if !edited {
            assert_eq!(place.objects(), objects, "{what}: no object");
        }
        listing(&place, vec![some()]);
        let out: Out = place.applies("once it can be read");
        assert_eq!(out.applied().len(), 8, "{what}");
    }
}

#[test]
fn t43_a_value_that_shows_up_between() {
    let place = Place::begun("late-value", with_a_secret());
    with_an_edit(&place);
    listing(
        &place,
        vec![Some(RedactionValues::default()), Some(known_values())],
    );
    let out = place.applies("a late value");
    assert_eq!(out.waits(), ["Bench pc000005 secret"]);
    assert_eq!(out.applied().len(), 7);
    let builds = place.program.built().len();
    assert_eq!(builds, 3, "the user's edit, the refusal, the end");
    let own = |text: &str| text.contains(VALUE);
    let tree = out.mem.files.0.values();
    assert!(
        !tree
            .into_iter()
            .any(|bytes| own(&String::from_utf8_lossy(bytes)))
    );
}
