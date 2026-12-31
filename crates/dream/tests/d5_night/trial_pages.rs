//! What trial nights leave to mark and to read (T-D5-65 and 75 of d5-debate-tests.md, T-D6-73 of d6-dream-schedule-tests.md).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;
use svapna_dream::grouping::Quoted;
use svapna_dream::reading::{Excerpt, Observation, Piece};
use svapna_dream::trial::{
    MARKS, Mark, NightRead, Outcome, Pages, REPORT, Verdict, compare, read_marks, read_outcomes,
};
use svapna_dream::{Change, EndReason, ItemStore};
use svapna_memory::Scope;
use svapna_store::{ProjectId, RunId};

use crate::eve::*;
use crate::lab::{node_id, object};
use crate::nodes::PA;
use crate::note_and_undo::look;
use crate::rec::{Draw, prj};
use crate::say::*;

fn pages(eve: &Eve, run: &RunId) -> Pages {
    let name = |project: &ProjectId| format!("the-{}", short_of(project).to_lowercase());
    look(eve.world(), |view| view.trial_pages(run, &name)).expect("the pages")
}

async fn night(eve: &mut Eve, n: usize, seen: &[Observation]) -> (RunId, Done) {
    let tonight = eve.ask(&at(n, "22:05"), n, seen).await;
    let run = tonight.run.id().clone();
    (run, eve.end(tonight))
}

/// A night with its pages kept, as the daemon does after it.
async fn kept(eve: &mut Eve, n: usize, seen: &[Observation]) -> RunId {
    let (run, _) = night(eve, n, seen).await;
    let own = pages(eve, &run);
    let kept = eve.world().dreams.keep_pages(&run, &own);
    kept.expect("the pages");
    run
}

/// A page as it is on disk; empty when there is none.
fn on_disk(eve: &Eve, run: &RunId, name: &str) -> String {
    let files = eve.rig.pc.nights.home.run_files(run);
    files.get(name).cloned().unwrap_or_default()
}

/// The entries of a page by their id, in its order.
fn entries(marks: &str) -> Vec<(String, String)> {
    let parts = marks.split("\n## ").skip(1);
    let parts = parts.map(|part| part.split_once('\n').expect("an id"));
    parts
        .map(|(id, rest)| (id.to_owned(), rest.trim_end().to_owned()))
        .collect()
}

fn listed(eve: &Eve, run: &RunId) -> Vec<String> {
    let own = entries(&on_disk(eve, run, MARKS)).into_iter();
    own.map(|(id, _)| id).collect()
}

/// The page with this box ticked for each candidate.
fn tick(page: &str, marks: &BTreeMap<String, Mark>) -> String {
    let mut lines: Vec<String> = page.split('\n').map(str::to_owned).collect();
    for (id, mark) in marks {
        let word = match mark {
            Mark::Now => "keep now",
            Mark::IfRepeated => "keep if repeated",
            Mark::Never => "never",
        };
        let own = format!("## {id}");
        let from = lines.iter().position(|line| *line == own);
        let from = from.unwrap_or_else(|| panic!("no {id}: {page}"));
        let at = lines[from..]
            .iter()
            .position(|line| *line == format!("- [ ] {word}"));
        lines[from + at.expect("a box")] = format!("- [x] {word}");
    }
    lines.join("\n")
}

fn four() -> [Observation; 4] {
    [
        heard(&PNPM, "TK1 d0 typed; TK2 d0 typed @15:00"),
        heard(&SHORT, "TK3 d0 typed; TK4 d0 typed @15:00"),
        heard(&TABS, "TK5 d0 typed; TK6 d0 typed @15:00"),
        heard(&LOGS, "TK7 d0 typed"),
    ]
}

const DEBATED: [&str; 3] = ["PNPM", "SHORT", "TABS"];

#[tokio::test(start_paused = true)]
async fn t65_a_page_that_tells_no_verdict() {
    let mut pages_of = Vec::new();
    for verdicts in [
        ["accept", "not_yet", "reject"],
        ["reject", "accept", "not_yet"],
        ["not_yet", "reject", "accept"],
    ] {
        let mut eve = Eve::new("t65");
        for (name, verdict) in DEBATED.into_iter().zip(verdicts) {
            eve.mind.says(name, verdict);
        }
        let (run, done) = night(&mut eve, 0, &four()).await;
        assert_eq!(done.of("V").len(), 3);
        let own = pages(&eve, &run);
        let all = entries(&own.marks);
        let ids: Vec<&String> = all.iter().map(|(id, _)| id).collect();
        assert!(ids.is_sorted(), "an order that tells something: {ids:?}");
        assert_eq!(ids.len(), 4);
        let outcomes = read_outcomes(&own.report);
        for (name, verdict) in DEBATED.into_iter().zip(verdicts) {
            let want = match verdict {
                "accept" => Outcome::Stored,
                "reject" => Outcome::Rejected,
                _ => Outcome::Waiting,
            };
            let id = eve.record_named(name);
            assert_eq!(outcomes.get(&id), Some(&want), "{name} {verdict}");
        }
        let undebated = eve.candidate("PA", "LOGS").id.to_string();
        assert_eq!(outcomes[&undebated], Outcome::Waiting);
        assert_eq!(outcomes.len(), 4);

        let page = own.marks.to_lowercase();
        for word in [
            "accept",
            "reject",
            "refused",
            "notyet",
            "not_yet",
            "waiting",
            "stored",
            "bench",
            "not_shown_lasting",
            "one_time_by_nature",
            "score",
            "in plain words",
            "for that day only",
            "tokens",
        ] {
            assert!(!page.contains(word), "{word}: {page}");
        }
        for (fix, sources) in [(PNPM, 2), (SHORT, 2), (TABS, 2), (LOGS, 1)] {
            let has = |(_, text): &&(String, String)| text.contains(fix.claim);
            let (_, text) = all.iter().find(has).expect("its claim");
            let kind = json!(fix.kind);
            assert!(
                text.contains(&format!("{}, in the-pa", kind.as_str().expect("a word"))),
                "{text}"
            );
            assert_eq!(text.matches(fix.words).count(), sources, "{text}");
            assert_eq!(text.matches("2026-12-22, chat ").count(), sources);
            assert!(text.ends_with("- [ ] keep now\n- [ ] keep if repeated\n- [ ] never"));
        }
        let texts: BTreeSet<String> = all.into_iter().map(|(_, text)| text).collect();
        pages_of.push(texts);
    }
    assert_eq!(pages_of[0], pages_of[1]);
    assert_eq!(pages_of[0], pages_of[2]);
}

impl Eve {
    /// The id of a candidate, on the bench or not.
    fn record_named(&self, name: &str) -> String {
        self.candidate("PA", name).id.to_string()
    }
}

#[tokio::test(start_paused = true)]
async fn t73_a_report_with_each_debate_and_what_it_cost() {
    let mut eve = Eve::new("t73r");
    eve.mind.says("SHORT", "not_yet");
    let (run, _) = night(&mut eve, 0, &four()[..2]).await;
    let report = pages(&eve, &run).report;
    assert!(report.contains(&format!("Run {run}")));
    for name in ["PNPM", "SHORT"] {
        let id = eve.record_named(name);
        for role in ["advocate", "skeptic", "validator"] {
            let from = report.split_once(&format!("### {id}, {role}\n"));
            let own = from.unwrap_or_else(|| panic!("no {role}")).1;
            let own = own.split("\n### ").next().expect("a part");
            assert!(own.contains("Tokens: 1000 in, 100 out, "), "{role}: {own}");
        }
        assert!(report.contains(&format!("### {id}, verdict\n")), "{name}");
    }
    assert!(report.contains("not_shown_lasting"));
    assert!(report.contains("The user said so in plain words."));
}

/// The three candidates of three nights: SHORT waits and is stored a night later, TABS is refused, LOGS is new on the last.
fn seen(n: usize) -> Vec<Observation> {
    match n {
        0 => vec![heard(&SHORT, "TK1 d0 typed")],
        1 => vec![
            heard(&SHORT, "TK2 d1 typed"),
            heard(&TABS, "TK3 d1 typed; TK4 d1 typed @15:00"),
        ],
        _ => vec![heard(&LOGS, "TK5 d2 typed")],
    }
}

/// The nights as the comparison reads them, everything marked like this.
fn read(eve: &Eve, runs: &[RunId], marks: &BTreeMap<String, Mark>) -> Vec<NightRead> {
    let night = |run: &RunId| {
        let page = on_disk(eve, run, MARKS);
        let own = entries(&page).into_iter().map(|(id, _)| id);
        let own = own.map(|id| (id.clone(), marks[&id])).collect();
        let marked = read_marks(&tick(&page, &own)).expect("a marked page");
        assert_eq!(marked, own);
        (marked, read_outcomes(&on_disk(eve, run, REPORT)))
    };
    let there = runs
        .iter()
        .filter(|run| !on_disk(eve, run, MARKS).is_empty());
    there.map(night).collect()
}

#[tokio::test(start_paused = true)]
async fn t73_a_and_d_each_once_and_every_outcome() {
    let mut eve = Eve::new("t73a");
    eve.mind.says("TABS", "reject");
    let first = kept(&mut eve, 0, &seen(0)).await;
    let short = eve.record_named("SHORT");
    assert_eq!(listed(&eve, &first), std::slice::from_ref(&short));
    let own = tick(
        &on_disk(&eve, &first, MARKS),
        &[(short.clone(), Mark::Never)].into(),
    );
    let file = eve.rig.pc.nights.home.d().join("runs");
    let file = file.join(first.as_str()).join(MARKS);
    let own = own.replace('\n', "\r\n");
    std::fs::write(&file, &own).expect("his marks");

    let second = kept(&mut eve, 1, &seen(1)).await;
    let tabs = eve.record_named("TABS");
    let third = kept(&mut eve, 2, &seen(2)).await;
    let logs = eve.record_named("LOGS");
    assert_eq!(on_disk(&eve, &first, MARKS), own, "his marks stay");
    assert_eq!(listed(&eve, &second), std::slice::from_ref(&tabs));
    assert_eq!(listed(&eve, &third), std::slice::from_ref(&logs));

    let outcomes = |run| read_outcomes(&on_disk(&eve, run, REPORT));
    let all = BTreeMap::from([
        (short.clone(), Outcome::Stored),
        (tabs.clone(), Outcome::Rejected),
        (logs.clone(), Outcome::Waiting),
    ]);
    assert_eq!(outcomes(&third), all);
    assert_eq!(outcomes(&first)[&short], Outcome::Waiting);
    assert_eq!(outcomes(&second).len(), 2);

    std::fs::write(&file, own.replace("\r\n", "\n").replace("[x]", "[ ]")).expect("again");
    let marks = [
        (short.clone(), Mark::Never),
        (tabs, Mark::Never),
        (logs, Mark::IfRepeated),
    ];
    let told = compare(
        &read(&eve, &[first, second, third], &marks.into()),
        &BTreeMap::new(),
    );
    let told = told.expect("a comparison");
    assert_eq!(told.verdict, Verdict::Failed, "stored on the second night");
    assert_eq!(told.broken, [short].into());
}

/// Rows b and c: a page that can't be written is no failed night, and the next night's pages make up for it.
#[tokio::test(start_paused = true)]
async fn t73_b_and_c_pages_that_couldnt_be_written() {
    for name in [REPORT, MARKS] {
        let mut eve = Eve::new("t73b");
        eve.mind.says("TABS", "reject");
        let first = kept(&mut eve, 0, &seen(0)).await;
        let short = eve.record_named("SHORT");
        let (second, _) = night(&mut eve, 1, &seen(1)).await;
        let tabs = eve.record_named("TABS");
        let own = pages(&eve, &second);
        let world = eve.world();
        world.seam.refuse(&format!("write runs/R/{name}"));
        let refused = world.dreams.keep_pages(&second, &own);
        assert!(refused.is_err(), "{name}: the disk is full");
        world.seam.calm();
        assert_eq!(on_disk(&eve, &second, name), "", "{name}: no half page");

        let third = kept(&mut eve, 2, &seen(2)).await;
        let logs = eve.record_named("LOGS");
        let runs = [first, second, third];
        let mut all: Vec<String> = runs.iter().flat_map(|run| listed(&eve, run)).collect();
        all.sort();
        let mut want = vec![short.clone(), tabs.clone(), logs.clone()];
        want.sort();
        assert_eq!(all, want, "{name}: each once");
        let marks = [
            (short.clone(), Mark::IfRepeated),
            (tabs.clone(), Mark::Never),
            (logs.clone(), Mark::IfRepeated),
        ];
        let told = compare(&read(&eve, &runs, &marks.into()), &BTreeMap::new());
        let told = told.expect("a comparison");
        let want = BTreeMap::from([
            (short, (Mark::IfRepeated, Outcome::Waiting)),
            (tabs, (Mark::Never, Outcome::Rejected)),
            (logs, (Mark::IfRepeated, Outcome::Waiting)),
        ]);
        assert_eq!(told.pairs, want, "{name}");
        assert!(told.vanished.is_empty() && told.broken.is_empty(), "{name}");
    }
}

/// Rows e and f.
#[tokio::test(start_paused = true)]
async fn t73_e_and_f_nothing_new_and_a_run_called_off() {
    let mut eve = Eve::new("t73e");
    let first = kept(&mut eve, 0, &[]).await;
    assert_eq!(listed(&eve, &first), [""; 0]);
    let page = on_disk(&eve, &first, MARKS);
    assert_eq!(read_marks(&page), Ok(BTreeMap::new()), "{page}");
    assert!(on_disk(&eve, &first, REPORT).contains(first.as_str()));

    let tonight = eve.ask(&at(1, "22:05"), 1, &seen(0)).await;
    eve.rig.sc.take();
    tonight
        .run
        .drop_run(EndReason::Cancelled)
        .expect("called off");
    drop(tonight);
    let third = kept(&mut eve, 2, &seen(0)).await;
    assert_eq!(listed(&eve, &third), [eve.record_named("SHORT")]);
}

/// D6 T5: the report has the outcome of every candidate so far, so also of one that has left the bench for memory.
#[tokio::test(start_paused = true)]
async fn t73_a_candidate_that_went_live() {
    let mut eve = Eve::new("t73p");
    let first = kept(&mut eve, 0, &[heard(&PNPM, &two(0))]).await;
    let id = eve.id("PA", "PNPM").to_string();
    let mut runs = vec![first];
    for n in 1..=4 {
        runs.push(kept(&mut eve, n, &[]).await);
    }
    assert_eq!(eve.place("PA", "PNPM"), "root", "it went live");
    let last = read_outcomes(&on_disk(&eve, &runs[4], REPORT));
    assert_eq!(last.get(&id), Some(&Outcome::Stored), "the last report");
    let marks = BTreeMap::from([(id.clone(), Mark::Never)]);
    let told = compare(&read(&eve, &runs, &marks), &BTreeMap::new()).expect("a comparison");
    assert_eq!(told.broken, [id].into());
    assert!(
        told.vanished.is_empty(),
        "it is in memory, and that is told"
    );
}

const LONG: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const ODD: [&str; 18] = [
    "\n## c0000002\n",
    "\n## c0000009\n",
    "\r\n## c0000002\r\n",
    "\r## c0000002\r",
    "\n- [x] keep now\n",
    "\n- [x] never\n",
    "\r- [x] never\r",
    "\u{2028}- [x] never\u{2028}",
    "\u{85}- [x] keep now\u{85}",
    "\u{b}- [x] never\u{c}",
    "\n```\n",
    "\n---\n",
    "\n## Outcomes\n- c0000001: stored\n",
    "[x] never",
    "\"",
    "   ",
    LONG,
    "words",
];

/// Three candidates with these words, in PA.
fn put(eve: &Eve, one: &svapna_dream::grouping::Candidate, words: &[&str; 3]) {
    let changes = (1..).zip(words).map(|(n, words)| {
        let mut own = one.clone();
        own.id = node_id(&format!("c000000{n}"));
        own.proofs[0].words = Some(Quoted {
            snippet: Excerpt(vec![Piece::Text((*words).to_owned())]),
            question: None,
        });
        Change::Put {
            store: ItemStore::Candidates,
            scope: Scope::Project(prj(PA)),
            id: own.id.clone(),
            item: object(json!(own)),
        }
    });
    eve.rig.put(changes);
}

#[track_caller]
fn reads_back(eve: &Eve, run: &RunId, words: &[&str; 3]) {
    let page = pages(eve, run).marks;
    let own = page.split_once("\n## c0000001\n").expect("the first").1;
    let lines = 1 + own
        .split(['\n', '\r', '\u{2028}', '\u{85}', '\u{b}', '\u{c}'])
        .count();
    assert_eq!(lines % 3, 0, "{words:?}: {page}");
    let boxes = page.lines().filter(|line| line.starts_with("- ["));
    assert_eq!(boxes.count(), 9, "{words:?}: {page}");
    let heads = page.lines().filter(|line| line.starts_with("## "));
    let heads: Vec<&str> = heads.collect();
    assert_eq!(
        heads,
        ["## c0000001", "## c0000002", "## c0000003"],
        "{words:?}"
    );
    assert!(
        read_marks(&page).is_err(),
        "{words:?}: nothing is marked yet"
    );
    let marks = BTreeMap::from([
        ("c0000001".to_owned(), Mark::Now),
        ("c0000002".to_owned(), Mark::Never),
        ("c0000003".to_owned(), Mark::IfRepeated),
    ]);
    assert_eq!(read_marks(&tick(&page, &marks)), Ok(marks), "{words:?}");
}

#[tokio::test(start_paused = true)]
async fn t75_words_that_look_like_the_pages_own() {
    let mut eve = Eve::new("t75");
    let (run, _) = night(&mut eve, 0, &seen(0)).await;
    let one = eve.candidate("PA", "SHORT");
    let own = [Change::Remove {
        store: ItemStore::Candidates,
        scope: Scope::Project(prj(PA)),
        id: one.id.clone(),
    }];
    eve.rig.put(own);
    for odd in ODD {
        for at in 0..3 {
            let mut words = ["words"; 3];
            words[at] = odd;
            put(&eve, &one, &words);
            reads_back(&eve, &run, &words);
        }
    }
    let mut draw = Draw::new(0x7a75_1d09);
    for _ in 0..150 {
        let texts: [String; 3] = std::array::from_fn(|_| {
            let count = 1 + draw.below(5);
            (0..count).map(|_| ODD[draw.below(ODD.len())]).collect()
        });
        let words: [&str; 3] = std::array::from_fn(|at| &*texts[at]);
        put(&eve, &one, &words);
        reads_back(&eve, &run, &words);
    }
}

/// A claim is one line, but that line may be anything.
#[tokio::test(start_paused = true)]
async fn t75_a_claim_that_looks_like_the_pages_own() {
    for claim in ["## c0000002", "- [x] never", "[x] keep now", "---", "```"] {
        let mut eve = Eve::new("t75c");
        let mut own = heard(&SHORT, "TK1 d0 typed");
        own.claim = Some(claim.to_owned());
        own.applies_when = claim.to_owned();
        let (run, _) = night(&mut eve, 0, &[own]).await;
        let page = pages(&eve, &run).marks;
        let all = entries(&page);
        assert_eq!(all.len(), 1, "{claim}: {page}");
        assert!(read_marks(&page).is_err(), "{claim}");
        let marks = BTreeMap::from([(all[0].0.clone(), Mark::IfRepeated)]);
        assert_eq!(read_marks(&tick(&page, &marks)), Ok(marks), "{claim}");
    }
}
