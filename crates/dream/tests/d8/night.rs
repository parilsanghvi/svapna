//! A night over a real memory that writes its `dreamed` line, and the test's own comparison of the trees before and after it.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use svapna_dream::scores::Facts;
use svapna_dream::{Decisions, DreamError, NightEnd};
use svapna_memory::{Change as Edit, CommitId};

use crate::build::Files;
use crate::h::{From, NewCommit, put_file};
use crate::lab::{Home, Night};
use crate::nodes::{PA, PB};
use crate::raw::{Look, Name};
use crate::rig::{Place, decisions_on, files_at};
use crate::user::diff;

/// What the scores and the lines of D8 need of a night on which no task got its label.
pub fn facts() -> Facts {
    Facts {
        model: "6a5ec930".to_owned(),
        ..Facts::default()
    }
}

pub fn with_facts(decisions: Decisions) -> Decisions {
    Decisions {
        facts: Some(facts()),
        ..decisions
    }
}

pub fn commit(place: &Place) -> Result<NightEnd, DreamError> {
    let decisions = with_facts(decisions_on(&place.night, place.base));
    place.run().commit_night(decisions, &place.program)
}

/// The lines of this kind, each as it stands in the ledger.
pub fn lines_of(home: &Home, kind: &str) -> Vec<Value> {
    if !home.has("ledger.jsonl") {
        return Vec::new();
    }
    let text = home.text("ledger.jsonl");
    let lines = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line"));
    let own = lines.filter(|line: &Value| line["event"]["kind"] == kind);
    own.collect()
}

/// What the run's own line says of each scope; none without a line, and never two.
pub fn dreamed(place: &Place) -> Option<Value> {
    let key = format!("dreamed:{}", place.id());
    let mut own = lines_of(&place.home, "dreamed");
    own.retain(|line| line["key"] == key);
    assert!(own.len() < 2, "{own:?}");
    let line = own.pop()?;
    assert_eq!(line["by"], json!(place.id().as_str()));
    let event = &line["event"];
    assert_eq!(
        (&event["model"], &event["logic"]),
        (&json!("6a5ec930"), &json!(1))
    );
    Some(short(&event["scopes"]))
}

/// The projects by their short names.
pub fn short(scopes: &Value) -> Value {
    let text = scopes.to_string().replace(PA, "PA").replace(PB, "PB");
    serde_json::from_str(&text).expect("json")
}

/// The seven lists by the trees alone; `back` are the hidden memories that came back.
pub fn by_trees(before: &Files, after: &Files, back: &BTreeSet<String>) -> Value {
    let (old, new) = (Look::at(before), Look::at(after));
    let mut all: BTreeMap<String, BTreeMap<&str, BTreeSet<String>>> = BTreeMap::new();
    let looks = [&old, &new];
    let names = looks
        .iter()
        .flat_map(|look| look.live.keys().chain(look.bench.keys()));
    let names: BTreeSet<&Name> = names.filter(|(_, id)| id != "root").collect();
    for name in names {
        let was_live = old.live.contains_key(name);
        let was_benched = old.bench.contains_key(name);
        let list = if let Some(raw) = new.live.get(name) {
            if was_live && old.parents(name) == new.parents(name) {
                continue;
            } else if was_live {
                "moved"
            } else if was_benched && back.contains(&name.1) {
                "returned"
            } else if raw.has("kind", "\"index\"") {
                "indexed"
            } else {
                "promoted"
            }
        } else if new.bench.contains_key(name) {
            match (was_live, was_benched) {
                (true, _) => "hidden",
                (_, true) => continue,
                _ => "benched",
            }
        } else {
            "deleted"
        };
        let scope = name.0.rsplit('/').next().expect("a scope").to_owned();
        let lists = all.entry(scope).or_default();
        lists.entry(list).or_default().insert(name.1.clone());
    }
    short(&json!(all))
}

/// A home whose memory svapna itself made on 30 Nov, with the night's files in it.
pub fn made_by_svapna(label: &str, night: Night) -> Place {
    let mut place = Place::new(label, night);
    place.close();
    let lab = &place.home.lab;
    let tree = lab.id_at(place.base, "");
    let when = "Fixture <fixture@example.test> 1795996800 +0000";
    let message = "svapna memory: init\n\nSvapna-Actor: svapna\nSvapna-Action: init\n";
    let text = format!("tree {tree}\nauthor {when}\ncommitter {when}\n\n{message}");
    let first = CommitId(lab.object("commit", text.as_bytes()));
    lab.set_live(first);
    lab.record(Some(first), None);
    place.base = first;
    place.open();
    place
}

/// Commits these files on top of memory as another program would, and lets svapna look.
pub fn from_outside(place: &Place, message: &str, change: impl FnOnce(&mut Files)) -> CommitId {
    let lab = &place.home.lab;
    let live = lab.live();
    let old = files_at(lab, live);
    let edits = diff(&old, &old.with(change)).into_iter();
    let edits = edits.map(|edit| match edit {
        Edit::Put { path, bytes } => put_file(path.as_str(), bytes),
        Edit::Remove { path } => crate::h::Change::Remove(path.to_string()),
    });
    let commit = NewCommit::new(From::At(live), message, edits.collect());
    let outside = lab.import(&[commit])[0];
    lab.set_live(outside);
    let _ = place.w().mem.recheck(Some(crate::h::real_git()));
    outside
}

/// The newest commit made anew with this time, since the clock of a test's memory stands still.
pub fn retimed(place: &mut Place, seconds: u64) -> CommitId {
    place.close();
    let lab = &place.home.lab;
    let text = lab.hg(&["cat-file", "commit", &lab.live().to_string()]);
    let (head, message) = text.split_once("\n\n").expect("a message");
    let lines = head.lines().map(|line| {
        if line.starts_with("author ") || line.starts_with("committer ") {
            let (who, _) = line.split_once("> ").expect("a time");
            format!("{who}> {seconds} +0000\n")
        } else {
            format!("{line}\n")
        }
    });
    let message = message.trim_end();
    let text = format!("{}\n{message}\n", lines.collect::<String>());
    let commit = CommitId(lab.object("commit", text.as_bytes()));
    lab.set_live(commit);
    lab.record(Some(commit), None);
    place.open();
    commit
}
