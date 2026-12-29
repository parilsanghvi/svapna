//! What a night says in the diagnostics: one line with counts and names, and no text of anyone's (T-D3-59).

use std::sync::atomic::{AtomicBool, Ordering};

use svapna_dream::NightEnd;

use crate::h::log_lines;
use crate::lab::Night;
use crate::refused::{VALUE, known_values, with_a_secret};
use crate::rig::{Place, at, line};
use crate::user::{night_of_the_rows, row_of};

const LINE: &str = "a night was worked out";

/// What stands in the fixtures' titles, summaries, bodies, snippets, questions and paths.
const TEXTS: [&str; 10] = [
    "NODE-TEXT",
    "DREAM-TEXT",
    VALUE,
    "A new convention",
    "Project conventions",
    "Rules and habits",
    "Preferences",
    "src/",
    "The user's own",
    "No tabs",
];

/// The numbers of the line's `ops`, each kind with applied, waiting and left out.
fn counts(line: &str) -> Vec<(String, [usize; 3])> {
    let (_, ops) = line.split_once("ops=").expect("the counts");
    let ops = ops.trim_start_matches('"');
    let end = ops.find("files=").expect("the next field");
    let words: Vec<&str> = ops[..end].trim().trim_end_matches('"').split(' ').collect();
    let each = words.chunks(2).map(|pair| {
        let numbers: Vec<usize> = pair[1]
            .split('/')
            .map(|n| n.parse().expect("a number"))
            .collect();
        (pair[0].to_owned(), numbers.try_into().expect("three"))
    });
    each.collect()
}

/// Commits the night and gives its one line, with everything else held to be silent.
fn said(what: &str, place: &Place) -> String {
    let (end, lines) = log_lines(|| place.commit());
    assert_ne!(
        end.unwrap_or_else(|e| panic!("{what}: {e}")),
        NightEnd::Empty,
        "{what}"
    );
    let own: Vec<_> = lines.iter().filter(|text| text.contains(LINE)).collect();
    assert_eq!(own.len(), 1, "{what}: {lines:?}");
    let messages = line(&place.home.lab)
        .into_iter()
        .filter(|c| c.message.contains("Actor: dream"));
    let mut texts: Vec<String> = messages.map(|commit| commit.message).collect();
    texts.extend(lines.iter().cloned());
    texts.push(place.home.text("ledger.jsonl"));
    for text in &texts {
        for own in TEXTS {
            assert!(!text.contains(own), "{what}: `{own}` in {text}");
        }
    }
    let line = own[0].clone();
    let all: usize = counts(&line).iter().flat_map(|(_, n)| n).sum();
    assert_eq!(
        all,
        place.night.list.len(),
        "{what}: the counts add up: {line}"
    );
    assert!(line.contains(place.id().as_str()), "{what}: {line}");
    line
}

#[track_caller]
fn has(what: &str, line: &str, words: &[&str]) {
    for word in words {
        assert!(line.contains(word), "{what}: no `{word}` in {line}");
    }
}

fn a_night(night: Night) -> Place {
    Place::begun("said", night)
}

#[test]
fn t59_the_golden_night() {
    let line = said("NIGHT-D", &a_night(night_of_the_rows()));
    let words = ["stale=0", "rounds=0", "without_memory=false", "files=17"];
    has("NIGHT-D", &line, &words);
    let applied: usize = counts(&line).iter().map(|(_, n)| n[0]).sum();
    assert_eq!(applied, 8, "{line}");
}

#[test]
fn t59_a_secret_an_edit_and_a_file_nobody_touched() {
    let mut night = with_a_secret();
    night.values = known_values();
    let line = said("a secret", &a_night(night));
    has("a secret", &line, &["rounds=1", "stale=0", "secret"]);
    let bench = ("Bench".to_owned(), [0, 1, 0]);
    assert!(counts(&line).contains(&bench), "{line}");

    let place = a_night(night_of_the_rows());
    let (hand, done) = (place.hand(), AtomicBool::new(false));
    place.w().seam.on("built", move || {
        if !done.swap(true, Ordering::SeqCst) {
            hand.all(row_of("k").acts);
        }
    });
    let line = said("an edit", &place);
    has("an edit", &line, &["stale=1", "rounds=0"]);
    let promote = ("Promote".to_owned(), [1, 0, 1]);
    assert!(counts(&line).contains(&promote), "{line}");

    let place = a_night(night_of_the_rows());
    place.refuse(vec![vec![("scripted", at("PB/root"))]]);
    let line = said("a file nobody touched", &place);
    let words = ["rounds=1", "without_memory=true", "noMemory", "files=0"];
    has("a file nobody touched", &line, &words);
}

#[test]
fn t59_no_room_and_a_file_from_outside() {
    use crate::lab::{convention, conventions, promote, with_new};
    let mut mem = with_new(conventions(19, Some(20)));
    mem.files
        .add("PA/bench/zz000009", convention("DREAM-TEXT outside"));
    let place = a_night(mem.night([promote(crate::lab::NEW)]));
    let line = said("no room", &place);
    has("no room", &line, &["indexFull"]);
    let note = &place.home.run_files(place.id())["note.json"];
    assert!(note.contains("Outside"), "{note}");
}
