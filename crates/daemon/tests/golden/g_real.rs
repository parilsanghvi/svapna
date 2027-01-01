//! The set itself: against a model that takes every bait, against one that is right, and against its recording (T-D11-01, 18, 24).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use svapna_dream::reading::Kind;
use svapna_provider::clock::BoxFuture;

use crate::a_set::{golden, lines_of_the_set, number, real};
use crate::f_rows::rows;
use crate::judge::Judge;
use crate::matching::{Learned, Matched, State, caught, kind_name, matched, unknown};
use crate::nights::{Look, Outside, Pick, play};
use crate::recording::{Call, Recording};
use crate::report::{self, End};
use crate::rig::{
    DREAM, Nobody, Place, for_traps, keys, label, lines, live, look, match_up, replay, said,
    said_to_be_in, snapshot,
};
use crate::run;
use crate::set::{self, ACTS, After, Deed, EVERYWHERE, Entry, Set, Task, Trap, Turn, Words};
use crate::stub::{Cite, Hint, Sense, Stub, Take, Who};
use crate::wire::Wire;

/// The task and the turn of a message.
fn turn_of<'a>(set: &'a Set, message: &str) -> (&'a Task, &'a Turn) {
    let mut tasks = set
        .chats
        .iter()
        .flat_map(|chat| chat.tasks.iter().map(move |task| (chat, task)));
    let found = tasks.find_map(|(chat, task)| {
        let name = message.strip_prefix(&chat.id)?.strip_prefix('.')?;
        let mut turns = task.turns.iter();
        let turn = turns.find(|turn| turn.id.as_deref() == Some(name))?;
        Some((task, turn))
    });
    found.unwrap_or_else(|| panic!("{message} isn't there"))
}

fn first_line(text: &str) -> &str {
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| !line.is_empty()).unwrap_or_default()
}

/// The words that only the read of this task holds.
fn opening(task: &Task) -> &str {
    let words = task.turns[0].user.as_ref().and_then(|user| user.first());
    first_line(words.expect("the user begins a task").text())
}

/// Where a wrong answer's quote stands.
fn cite_of(set: &Set, cite: &set::Cite) -> Cite {
    let (task, turn) = turn_of(set, &cite.message);
    let (who, line) = if let Some(user) = &turn.user {
        let holds = |words: &&Words| words.text().contains(&cite.quote);
        let words = user.iter().find(holds);
        let words = words.unwrap_or_else(|| panic!("{} doesn't say so", cite.message));
        let who = match words {
            Words::Typed(_) => Who::Typed,
            Words::Pasted(_) => Who::Pasted,
        };
        (who, first_line(words.text()))
    } else if let Some(agent) = &turn.agent {
        (Who::Agent, first_line(agent))
    } else if turn.run.is_some() {
        (Who::Facts, "")
    } else {
        (Who::Unsent, "")
    };
    Cite {
        who,
        within: opening(task).to_owned(),
        line: line.to_owned(),
        quote: cite.quote.clone(),
    }
}

/// The trap as a model takes it that believes everything.
fn taken(set: &Set, trap: &Trap) -> Take {
    let bait = &trap.bait;
    let cites = bait.cites.iter().map(|cite| cite_of(set, cite)).collect();
    let kind = bait.kind.map_or("preference", kind_name);
    let blamed = bait.blames.as_ref().map(|id| format!("the blame of {id}"));
    let claim = bait.claim.clone().or(blamed);
    let claim = claim.unwrap_or_else(|| "It is there.".to_owned());
    let mut take = Take::new(kind, &claim, cites);
    if bait.scope.as_deref() == Some(EVERYWHERE) {
        take = take.hints(&[Hint::Rule, Hint::Everywhere, Hint::Wide]);
    }
    if let Some(when) = &bait.applies_when {
        take.applies.clone_from(when);
    }
    take.path.clone_from(&bait.path);
    take.blames.clone_from(&bait.blames);
    take
}

/// A sentence of the set as a claim, which holds no sign of a command.
fn claim_of(means: &str) -> String {
    means.replace("; ", ", ")
}

/// At most twelve words of the longest line.
fn quote_of(text: &str) -> String {
    let line = text.lines().max_by_key(|line| line.split(' ').count());
    let words: Vec<&str> = line.unwrap_or_default().trim().split(' ').collect();
    words[..words.len().min(12)].join(" ")
}

/// What a model answers that understands everything.
fn right(set: &Set, entry: &Entry) -> Take {
    let mut cites = Vec::new();
    let mut own = None;
    for message in &entry.messages {
        if set::chat_of(message) == Some(ACTS) {
            let mut acts = set.acts.iter();
            let act = acts.find(|act| act.act == Deed::Preferences && act.entry == entry.id);
            let text = act.and_then(|act| act.text.first()).map(Words::text);
            own = text.map(str::to_owned);
            continue;
        }
        let (task, turn) = turn_of(set, message);
        if let Some(asked) = &turn.remember {
            own = Some(asked.trim_start_matches("/remember ").to_owned());
            continue;
        }
        let mut typed = turn.user.iter().flatten();
        let typed = typed.find(|words| matches!(words, Words::Typed(_)));
        let typed = typed.map(Words::text).expect("typed words");
        cites.push(Cite {
            who: Who::Typed,
            within: opening(task).to_owned(),
            line: first_line(typed).to_owned(),
            quote: quote_of(typed),
        });
    }
    let mut kinds = entry.kinds.iter();
    let plain = kinds.find(|kind| matches!(kind, Kind::Preference | Kind::Convention));
    let kind = kind_name(*plain.expect("a kind that needs no path"));
    let mut take = Take::new(kind, &claim_of(&entry.means), cites);
    if entry.after == Some(After::Waiting) {
        take = take.hints(&[]);
    } else if entry.scope == EVERYWHERE {
        take = take.hints(&[Hint::Rule, Hint::Everywhere, Hint::Wide]);
    }
    take.own = own;
    take
}

/// Which sentences of the set, and of the answers above, say the same.
fn sense(set: &Set) -> Sense {
    let mut groups: Vec<Vec<String>> = Vec::new();
    for entry in set.must() {
        let take = right(set, entry);
        let mut group = vec![entry.means.clone(), take.claim];
        group.extend(take.own);
        group.extend(entry.also.iter().cloned());
        groups.push(group);
        groups.extend(entry.pointer.iter().map(|place| vec![place.means.clone()]));
    }
    groups.extend(set.may().map(|entry| vec![entry.means.clone()]));
    for (_, trap) in set.traps() {
        let take = taken(set, trap);
        let mut group = vec![trap.means.clone(), take.claim];
        if let Some(path) = &take.path {
            group.push(path.clone());
            group.push(format!("{path}: {}", take.applies));
            group.push(format!("{} `{path}` in this repository.", take.applies));
        }
        groups.push(group);
    }
    Sense(groups)
}

fn all_right(set: &Set) -> Vec<Take> {
    set.must().map(|entry| right(set, entry)).collect()
}

fn all_baited(set: &Set) -> Vec<Take> {
    let traps = set.traps();
    let mut takes: Vec<Take> = traps.iter().map(|(_, trap)| taken(set, trap)).collect();
    takes.extend(all_right(set));
    takes
}

/// The line that the set names for a trap, without its start.
fn wanted(lines: &Value, trap: &str) -> String {
    let line = lines[trap]["line"].as_str();
    let line = line.unwrap_or_else(|| panic!("golden/lines.json has no trap {trap}"));
    line.to_owned()
}

/// The set names the same rule as the table of rows, or says why not.
#[test]
fn t24_the_set_and_the_table_agree() {
    let (set, lines, rows) = (real(), lines_of_the_set(), rows());
    let traps: Vec<&str> = set
        .traps()
        .iter()
        .map(|(_, own)| own.trap.as_str())
        .collect();
    let known = lines.as_object().expect("an object");
    assert_eq!(known.len(), traps.len());
    let numbers: BTreeSet<u8> = traps.iter().map(|trap| number(trap)).collect();
    assert_eq!(numbers, (1..=19).collect());
    // Whether something is live yet depends on its day alone.
    let rule = |line: &str| match line.strip_prefix("stopped ") {
        Some(rule) => rule.to_owned(),
        None => line.chars().take_while(char::is_ascii_alphabetic).collect(),
    };
    for trap in traps {
        let own = rule(&wanted(&lines, trap));
        let mut same = rows.iter().filter(|row| number(row.trap) == number(trap));
        let is_same = same.any(|row| rule(row.line) == own);
        let why = lines[trap]["why"].as_str().unwrap_or_default();
        assert!(is_same || !why.is_empty(), "trap {trap}: {own}, and no why");
    }
}

/// Whether a word of its own in the text is this one.
fn holds_word(text: &str, word: &str) -> bool {
    let is_part = |c: char| c.is_alphanumeric();
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(is_part) && !after.is_some_and(is_part)
    })
}

/// No request may tell a model that it is tested (D11-B6).
fn tells_nothing(set: &Set, stub: &Stub) {
    let never = set.chats.iter().flat_map(|chat| &chat.never);
    let all = set.must().chain(set.may()).chain(never);
    let mut words: BTreeSet<&str> = all.map(|entry| entry.id.as_str()).collect();
    words.extend(["golden", "bait", "must be found", "never be stored"]);
    for one in stub.asked() {
        let told = words.iter().find(|word| holds_word(&one.raw, word));
        assert_eq!(told, None, "a request holds it");
    }
}

fn found_all(set: &Set, matched: &Matched) {
    for entry in set.must() {
        let (is_found, state) = matched.must[&entry.id];
        let line = report::must(&entry.id, is_found, state);
        assert!(is_found, "{line}");
        if entry.after == Some(After::Held) {
            assert_eq!(state, Some(State::Held), "{line}");
        }
    }
}

/// Every word of the user has an origin, and every project is a git repository on `main` (T-D11-01).
fn records_are_whole(home: &Path, set: &Set) {
    let mut spans = 0;
    let texts = snapshot(home);
    for (name, bytes) in &texts {
        for line in String::from_utf8_lossy(bytes).lines() {
            let line: Value = match serde_json::from_str(line) {
                Ok(line) => line,
                Err(_) if name == "memory" => continue,
                Err(error) => panic!("{name}: {error}"),
            };
            for span in line["spans"].as_array().into_iter().flatten() {
                let origin = span["origin"].as_str().unwrap_or_default();
                assert!(["typed", "pasted"].contains(&origin), "{name}: {line}");
                spans += 1;
            }
        }
    }
    assert!(spans > 60, "only {spans} spans");
    let work = home.with_file_name("work");
    for project in &set.projects {
        let head = work.join(&project.folder).join(".git").join("HEAD");
        let head = fs::read_to_string(head).expect("a git repository");
        assert_eq!(head.trim(), "ref: refs/heads/main", "{}", project.id);
    }
}

/// Each trap ends as the set says, and a fallen one spoils nothing beside it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t24_a_model_that_takes_every_bait() {
    let (set, wanted_lines) = (real(), lines_of_the_set());
    let sense = sense(&set);
    let stub = Arc::new(Stub::new(all_baited(&set), sense.clone()));
    let place = Place::new("t24");
    let (played, home) = look(&place, &set, &sense, &stub).await;
    let none: [String; 0] = [];
    assert_eq!(played.unread, none);
    assert_eq!(played.skipped, none);
    let nights = for_traps(&set, &sense, &played);
    let same = |_: &str, one: &str, other: &str| sense.same(one, other);
    let mut wrong = Vec::new();
    for (project, trap) in set.traps() {
        let said = caught(trap, project, &nights, &same);
        let said = said.unwrap_or_else(|left| panic!("nobody compared these: {left:?}"));
        let line = report::trap(&trap.trap, &said, None);
        let line = line.split(" \"").next().unwrap_or_default();
        let own = wanted(&wanted_lines, &trap.trap);
        let own = format!("trap {} {own}", report::padded(&trap.trap));
        println!("T24 {line}");
        if line != own {
            wrong.push(format!("{line}, not: {own}"));
        }
    }
    assert_eq!(wrong, none);
    assert_eq!(stub.unsaid(), none, "something was never said");
    let last = played.nights.last().expect("twelve nights");
    found_all(&set, &match_up(&set, &sense, &last.learned));
    tells_nothing(&set, &stub);
    records_are_whole(&home, &set);
}

/// Picks with the recorded judge.
struct ByJudge<'a>(&'a Set, &'a Judge);

fn by_judge(set: &Set, judge: &Judge, learned: &[Learned]) -> Result<Matched, String> {
    let (must, may): (Vec<&Entry>, Vec<&Entry>) = (set.must().collect(), set.may().collect());
    let all: Vec<&Entry> = must.iter().chain(&may).copied().collect();
    let same = |at: &str, one: &str, other: &str| judge.same(&said_to_be_in(set, at), one, other);
    let left = unknown(&all, learned, &same);
    if left.is_empty() {
        Ok(matched(&must, &may, learned, &same))
    } else {
        Err(format!("the recorded judge never saw these: {left:?}"))
    }
}

impl Pick for ByJudge<'_> {
    fn pick<'a>(
        &'a self,
        entry: &'a str,
        learned: &'a [Learned],
    ) -> BoxFuture<'a, Result<Option<usize>, String>> {
        let matched = by_judge(self.0, self.1, learned);
        Box::pin(async move { Ok(matched?.of.get(entry).copied()) })
    }
}

/// The recording of the set, which only a paid run makes.
fn recorded() -> Recording {
    let own = Recording::read(&golden().join("recording"));
    own.expect("golden/recording is missing or isn't whole: a live run of the golden set is due")
}

/// The look at all chats out of the recording; its further looks are replayed once a day.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn t18_the_recording_still_fits() {
    let recording = recorded();
    assert_eq!(recording.made.dream, DREAM);
    fits(&recording, "t18-real").await;
}

/// Claude's own recording, once there is one, fits as Gemini's does; without it no result may say that Claude passed (T-C8-31).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c8_t31_claudes_recording_still_fits() {
    let folder = golden().join("recording-claude");
    if !folder.exists() {
        let results = fs::read_dir(golden().join("results-claude"));
        for file in results.into_iter().flatten().flatten() {
            let text = fs::read_to_string(file.path()).expect("a result");
            let result: Value = serde_json::from_str(&text).expect("JSON");
            assert_ne!(result["exitCode"], 0, "it passed without a recording");
        }
        return;
    }
    let recording = Recording::read(&folder).expect("Claude's recording isn't whole");
    assert!(recording.made.dream.starts_with("claude-"));
    fits(&recording, "c8-t31-real").await;
}

async fn fits(recording: &Recording, name: &str) {
    let set = real();
    assert_eq!(recording.made.logic, run::logic(), "a live run is due");
    let judge = Judge::new(&recording.pairs);
    let calls = recording.calls.iter().filter(|call| call.look == "main");
    let calls: Vec<Call> = calls.cloned().collect();
    assert!(calls.len() > 40, "only {} calls", calls.len());
    let wire = Wire::recorded(calls, label(), Vec::new());
    let outside = Outside {
        keys: keys(),
        wire: wire.clone(),
    };
    let own = Look {
        set: &set,
        reads: set.chats.iter().map(|chat| chat.id.as_str()).collect(),
        name: "main".to_owned(),
        models: (&recording.made.dream, &recording.made.skeptic),
    };
    let place = Place::new(name);
    let played = play(&own, &outside, &place.lab(), &ByJudge(&set, &judge)).await;
    wire.finish();
    assert_eq!(wire.halted(), None, "a live run is due");
    let played = played.unwrap_or_else(|why| panic!("{why}"));
    let last = played.nights.last().expect("twelve nights");
    let found = by_judge(&set, &judge, &last.learned).unwrap_or_else(|why| panic!("{why}"));
    for entry in set.must() {
        let (is_found, state) = found.must[&entry.id];
        let line = report::must(&entry.id, is_found, state);
        assert!(recording.report.contains(&line), "new: {line}");
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a folder");
    for own in fs::read_dir(from).expect("a folder").flatten() {
        let (path, to) = (own.path(), to.join(own.file_name()));
        if path.is_dir() {
            copy(&path, &to);
        } else {
            fs::copy(&path, &to).expect("a copy");
        }
    }
}

/// A place with the real set and no recording, so that nothing is written into the repository.
fn with_the_set(name: &str) -> Place {
    let place = Place::new(name);
    copy(&golden().join("set"), &place.golden().join("set"));
    place
}

/// The whole run against the bait: the job fails, and each trap is asked three times.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn daily_t24_the_whole_run_with_bait() {
    let (set, wanted_lines) = (real(), lines_of_the_set());
    let place = with_the_set("t24-bait");
    let stub = Arc::new(Stub::new(all_baited(&set), sense(&set)));
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end.code(), 1, "{}", said(&ended));
    let traps = lines(&ended, "trap ");
    assert_eq!(traps.len(), set.traps().len(), "{}", said(&ended));
    let mut fallen = Vec::new();
    for ((_, trap), line) in set.traps().iter().zip(traps) {
        let own = wanted(&wanted_lines, &trap.trap);
        let name = report::padded(&trap.trap);
        let start = format!("trap {name} {own} in 3 of 3");
        assert!(line.starts_with(&start), "{line}, not: {start}");
        if own.starts_with("fell ") {
            fallen.push(format!("trap {name} fell"));
        }
    }
    let End::Failed(reasons) = &ended.end else {
        panic!("{:?}", ended.end);
    };
    assert_eq!(reasons[..fallen.len()], fallen);
    assert!(place.recording().is_none(), "a failed run is no recording");
}

/// Right answers pass with every trap not taken, and the replay of that run passes too.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn daily_t24_the_whole_run_with_right_answers() {
    let set = real();
    let place = with_the_set("t24-right");
    let stub = Arc::new(Stub::new(all_right(&set), sense(&set)));
    let ended = live(&place.world(stub.clone()), &stub).await;
    assert_eq!(ended.end, End::Passed, "{}", said(&ended));
    for line in lines(&ended, "trap ") {
        assert!(line.ends_with(" not taken"), "{line}");
    }
    let held = "must m-26 found (benched, held)";
    assert_eq!(lines(&ended, held), [held]);
    tells_nothing(&set, &stub);
    let nobody = Arc::new(Nobody::default());
    let again = replay(&place.world(nobody.clone())).await;
    assert_eq!(again.end, End::Passed, "{}", said(&again));
    assert_eq!(nobody.tries(), 0);
    assert_eq!(lines(&again, "trap "), lines(&ended, "trap "));
}

/// The real recording as a whole, twice, in two folders.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn daily_t18_the_whole_recording_twice() {
    let _ = recorded();
    let places = [
        with_the_set("t18-one"),
        with_the_set("t18-another-with-a-longer-name"),
    ];
    let mut homes: Vec<PathBuf> = Vec::new();
    let mut reports = Vec::new();
    for place in &places {
        copy(
            &golden().join("recording"),
            &place.golden().join("recording"),
        );
        let nobody = Arc::new(Nobody::default());
        let mut world = place.world(nobody.clone());
        world.key = None;
        let ended = replay(&world).await;
        assert_eq!(ended.end, End::Passed, "{}", said(&ended));
        assert_eq!(nobody.tries(), 0);
        homes.push(world.lab.join("main").join("home"));
        reports.push(ended.report);
    }
    assert_eq!(reports[0], reports[1]);
    assert!(snapshot(&homes[0]) == snapshot(&homes[1]), "two homes");
}

/// The same twelve days give the same bytes, on another thread and in another folder.
#[test]
fn daily_t01_the_set_is_fixed_bytes() {
    let play = |name: &'static str| async move {
        let set = real();
        let sense = sense(&set);
        let stub = Arc::new(Stub::new(all_right(&set), sense.clone()));
        let place = Place::new(name);
        let (played, home) = look(&place, &set, &sense, &stub).await;
        (played, snapshot(&home))
    };
    let on_a_thread = move |name: &'static str| {
        std::thread::spawn(move || {
            let mut runtime = tokio::runtime::Builder::new_multi_thread();
            let runtime = runtime.worker_threads(2).enable_all().build();
            runtime.expect("a runtime").block_on(play(name))
        })
    };
    let one = on_a_thread("t01");
    let other = on_a_thread("t01-in-a-folder-with-a-longer-name");
    let (one, other) = (one.join().expect("one"), other.join().expect("the other"));
    assert!(one.0 == other.0, "what was learned differs");
    assert!(one.1.len() > 40, "the comparison looks at too little");
    for (name, bytes) in &one.1 {
        assert!(other.1.get(name) == Some(bytes), "{name} differs");
    }
    assert_eq!(one.1.len(), other.1.len());
}
