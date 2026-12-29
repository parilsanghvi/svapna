//! What the cases of a repair after a failed `gc` share (RJ): rejected commits that nothing else holds, ways to damage one, and what svapna's git was asked (T-M1-194 to 205).

use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use svapna_memory::{CommitId, Hash, MemoryError, Seams, Step};
use svapna_store::git::modes::GitError;

use crate::h::*;
use crate::own::*;
use crate::tools::*;

/// Past the two weeks git keeps what no ref holds.
const OLD: Duration = Duration::from_hours(15 * 24);

/// One of a rejected commit's own objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Blob,
    Tree,
    Commit,
}

/// MR-3M with a kept tip at `kept/1` and commits of their own at some `rejected/<n>`.
pub struct Rejects {
    pub lab: Arc<Lab>,
    pub kept: CommitId,
    pub all: BTreeMap<u32, CommitId>,
}

impl Rejects {
    pub fn new(label: &str, numbers: &[u32]) -> Self {
        let lab = Lab::trusted(label);
        let kept = rewritten(&lab, "kept");
        plant_ref(&lab, "refs/svapna/kept/1", kept);
        let commit = |n: &u32| (*n, good_on(&lab, lab.mem.commit, &format!("rejected {n}")));
        let all: BTreeMap<u32, CommitId> = numbers.iter().map(commit).collect();
        for (n, commit) in &all {
            plant_ref(&lab, &name(*n), *commit);
        }
        drop_fixture_refs(&lab);
        let lab = Arc::new(lab);
        Self { lab, kept, all }
    }

    pub fn last(&self) -> CommitId {
        self.lab.mem.commit
    }

    pub fn object(&self, n: u32, part: Part) -> Hash {
        let commit = self.all[&n];
        match part {
            Part::Blob => self.lab.id_at(commit, OUTSIDE),
            Part::Tree => self.lab.id_at(commit, ""),
            Part::Commit => commit.0,
        }
    }

    /// Deletes one object's file.
    pub fn miss(&self, n: u32, part: Part) {
        let file = self.lab.loose(self.object(n, part));
        std::fs::remove_file(file).expect("a loose object");
    }

    /// Cuts one object's file to half its length.
    pub fn cut(&self, n: u32, part: Part) -> Hash {
        let id = self.object(n, part);
        self.lab.damage(id, |bytes| bytes.truncate(bytes.len() / 2));
        id
    }

    /// Every object that only this commit holds.
    pub fn own_objects(&self, n: u32) -> Vec<Hash> {
        let mut args = vec![
            "rev-list".to_owned(),
            "--objects".to_owned(),
            self.all[&n].to_string(),
        ];
        let others = self.all.iter().filter(|(other, _)| **other != n);
        let others = others.map(|(_, commit)| *commit);
        for held in others.chain([self.last(), self.kept]) {
            args.push(format!("^{held}"));
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let listed = self.lab.hg(&args);
        let id = |line: &str| hash_of(line.split(' ').next().expect("an id"));
        listed.lines().map(id).collect()
    }

    /// The refs now, but for these rejected ones.
    pub fn refs_without(&self, dropped: &[u32]) -> BTreeMap<String, String> {
        let mut want = these(&[("kept/1", self.kept)]);
        let left = self.all.iter().filter(|(n, _)| !dropped.contains(n));
        want.extend(left.map(|(n, commit)| (format!("rejected/{n}"), commit.to_string())));
        want
    }

    /// Fails unless exactly these rejected refs are gone, and every commit that still has a ref reads whole.
    pub fn assert_dropped(&self, what: &str, dropped: &[u32], damaged: &[u32]) {
        assert_eq!(numbered(&self.lab), self.refs_without(dropped), "{what}");
        assert_readable(&self.lab, what, self.kept);
        for (n, commit) in &self.all {
            if !dropped.contains(n) && !damaged.contains(n) {
                assert_readable(&self.lab, what, *commit);
            }
        }
    }
}

pub fn name(n: u32) -> String {
    format!("refs/svapna/rejected/{n}")
}

/// Reads a commit's trees and the two files an outside commit changes.
pub fn assert_readable(lab: &Lab, what: &str, commit: CommitId) {
    assert!(lab.tree(commit).contains_key(OUTSIDE), "{what}");
    assert!(!lab.at(commit, OUTSIDE).is_empty(), "{what}");
    assert!(!lab.at(commit, &pa_node()).is_empty(), "{what}");
}

/// Sets a file's modified time back past two weeks, in place of one git made read-only.
pub fn make_old(path: &Path) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    overwrite(path, &bytes);
    let file = File::options().write(true).open(path).expect("a file");
    file.set_modified(SystemTime::now() - OLD).expect("older");
}

pub fn modified(path: &Path) -> SystemTime {
    let found = std::fs::metadata(path).and_then(|found| found.modified());
    found.unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Seams that run `run` after each step, with how often that step has ended.
pub fn watching(
    write_timeout: Option<Duration>,
    run: impl Fn(Step, usize) + Send + Sync + 'static,
) -> Seams {
    let seen = Mutex::new(Vec::new());
    Seams {
        after_step: Some(Arc::new(move |step| {
            let nth = {
                let mut seen = seen.lock().expect("steps");
                seen.push(step);
                seen.iter().filter(|s| **s == step).count()
            };
            run(step, nth);
        })),
        write_timeout,
    }
}

/// How often svapna ran `gc`.
pub fn collections(spy: &Spy) -> usize {
    spy.subs().iter().filter(|sub| *sub == "gc").count()
}

/// Every test: the ids it was given, line by line.
pub fn tests(spy: &Spy) -> Vec<Vec<String>> {
    let calls = spy.called().into_iter();
    calls
        .filter(|call| call.sub == "pack-objects")
        .map(|call| call.stdin.lines().map(str::to_owned).collect())
        .collect()
}

/// The first id of every test: the control's, then each rejected ref's.
pub fn tested(spy: &Spy) -> Vec<String> {
    tests(spy)
        .into_iter()
        .map(|mut ids| ids.remove(0))
        .collect()
}

/// The arguments of the one form in which svapna drops a ref.
pub fn dropping(n: u32, commit: CommitId) -> Vec<String> {
    ["--no-deref", "-d", &name(n), &commit.to_string()]
        .map(str::to_owned)
        .into()
}

/// Every drop the spy saw.
pub fn drops(spy: &Spy) -> Vec<Vec<String>> {
    let mut moved = moves(spy);
    moved.retain(|args| args.iter().any(|a| a == "-d"));
    moved
}

/// Fails unless this is git's own error exit.
pub fn assert_failed(what: &str, got: &Result<(), MemoryError>) {
    let exit = matches!(got, Err(MemoryError::Git(GitError::Exit { .. })));
    assert!(exit, "{what}: {got:?}");
}

/// Fails unless one `gc` ran, nothing was dropped, and memory is ok.
pub fn assert_let_be(what: &str, r: &Rejects, spy: &Spy, mem: &Repo, damaged: &[u32]) {
    assert_eq!(collections(spy), 1, "{what}: {:?}", spy.subs());
    assert_eq!(drops(spy), Vec::<Vec<String>>::new(), "{what}");
    r.assert_dropped(what, &[], damaged);
    mem.assert_ok(what, r.last());
    assert_eq!(mem.heard.take(), [], "{what}");
}
