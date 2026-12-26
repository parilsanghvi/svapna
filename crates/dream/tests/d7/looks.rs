//! What a look finds in a real checkout (T-D7-47), and what happens around one (T-D7-45).

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use svapna_dream::NightEnd;
use svapna_dream::scores::is_gone;
use svapna_memory::{Action, Checkout, CodeRef, CommitId, Resolver};
use svapna_store::git::modes::GuardedGit;
use svapna_store::git::run::Cancel;

use crate::build::code_ref;
use crate::built::at;
use crate::h::{Lab, TestClock, real_git, snap};
use crate::real::Real;
use crate::user::Hand;
use crate::world::*;

#[derive(Debug)]
struct GoOn;

impl Cancel for GoOn {
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// A project's folder with real commits.
struct Checked {
    lab: Lab,
    dir: PathBuf,
}

impl Checked {
    /// `src/kept.rs` on `main`, and the user on the branch `feature`.
    fn new(label: &str) -> Self {
        let lab = Lab::new(label);
        let dir = lab.dir.join("project");
        std::fs::create_dir_all(dir.join("src")).expect("a folder");
        let checked = Self { lab, dir };
        checked.git(&["init", "-q", "-b", "main"]);
        checked.put("src/kept.rs", "fn kept() {}\n");
        checked.git(&["checkout", "-q", "-b", "feature"]);
        checked
    }

    fn git(&self, args: &[&str]) -> String {
        let mut cmd = Command::new(real_git());
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().to_uppercase().starts_with("GIT_") {
                cmd.env_remove(key);
            }
        }
        for who in ["AUTHOR", "COMMITTER"] {
            cmd.env(format!("GIT_{who}_NAME"), "Fixture");
            cmd.env(format!("GIT_{who}_EMAIL"), "fixture@example.test");
        }
        let cmd = cmd
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "NUL")
            .current_dir(&self.dir)
            .args(args);
        let out = cmd.output().expect("git");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "git {args:?}: {stderr}");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// Writes a file and commits everything.
    fn put(&self, path: &str, text: &str) {
        let file = self.dir.join(path);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
        std::fs::write(file, text).expect("a file");
        self.commit();
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "a change"]);
    }

    /// PTR's reference, as it was recorded on `feature`.
    fn pointer(&self, path: &str) -> CodeRef {
        CodeRef {
            branch: Some("feature".to_owned()),
            commit: self.git(&["rev-parse", "HEAD"]),
            ..code_ref(path)
        }
    }

    /// What a look says, which leaves the folder as it is.
    fn look(&self, code: &CodeRef) -> Option<bool> {
        let clock = Arc::new(TestClock::new());
        let git = GuardedGit::new(Some(real_git()), self.lab.home.clone(), clock);
        let resolver = Resolver::new(Arc::new(git));
        let here = Checkout::At(self.dir.clone());
        let before = snap(&self.dir);
        let memory: CommitId = commit(1);
        let states = resolver.check_project(
            &project(PA),
            &here,
            memory,
            std::slice::from_ref(code),
            &GoOn,
        );
        assert!(snap(&self.dir) == before, "a look changed the folder");
        is_gone(&states)
    }
}

const FOUND: Option<bool> = Some(false);
const GONE: Option<bool> = Some(true);

#[test]
fn t47_a_branch_that_is_deleted() {
    for (row, is_merged, wanted) in [("a", true, FOUND), ("b", false, GONE)] {
        let co = Checked::new("squashed");
        co.put("src/ptr.rs", "fn ptr() {}\n");
        let code = co.pointer("src/ptr.rs");
        assert_eq!(co.look(&code), FOUND, "{row}: on its branch");
        co.git(&["checkout", "-q", "main"]);
        if is_merged {
            co.git(&["merge", "-q", "--squash", "feature"]);
            co.commit();
        }
        co.git(&["branch", "-q", "-D", "feature"]);
        assert_eq!(co.look(&code), wanted, "{row}");
    }
}

#[test]
fn t47_a_file_that_moves() {
    let co = Checked::new("renamed");
    co.put("src/ptr.rs", "fn ptr() {}\n");
    let code = co.pointer("src/ptr.rs");
    co.git(&["mv", "src/ptr.rs", "src/other.rs"]);
    assert_eq!(co.look(&code), FOUND, "e: only commits count");
    co.commit();
    assert_eq!(co.look(&code), GONE, "c");

    let co = Checked::new("folder");
    co.put("area/one.rs", "fn one() {}\n");
    let code = co.pointer("area");
    assert_eq!(co.look(&code), FOUND, "d: the folder");
    std::fs::remove_dir_all(co.dir.join("area")).expect("the folder");
    co.put("area", "now a file\n");
    assert_eq!(co.look(&code), FOUND, "d: the file");
}

#[test]
fn t47_the_user_stands_on_another_branch() {
    let co = Checked::new("elsewhere");
    co.put("src/ptr.rs", "fn ptr() {}\n");
    let code = co.pointer("src/ptr.rs");
    co.git(&["checkout", "-q", "-b", "other"]);
    std::fs::remove_file(co.dir.join("src/ptr.rs")).expect("the file");
    std::fs::write(co.dir.join("src/new.rs"), "not committed\n").expect("a file");
    assert_eq!(co.look(&code), FOUND, "e");
}

fn two_pointers() -> Real {
    let world = World::new(&[IDX, CONV, PTR, PTR2])
        .code(PTR, &[(0, Some(true))])
        .code(PTR2, &[(0, Some(true))]);
    let scores = [(CONV, 50_000), (PTR, 60_000), (PTR2, 60_000)];
    let mut real = Real::after("two-pointers", world, 0, &scores);
    real.sleep([1]);
    real
}

fn look(n: i64) -> String {
    format!("look:{PA}:{}", day_text(n))
}

#[test]
fn t45_a_folder_that_cannot_be_asked() {
    let mut real = two_pointers();
    let (decisions, mut around) = real.ready(2);
    around.is_away = true;
    real.begin();
    let end = real.commit(decisions, &around).expect("the night");
    assert_eq!(end, NightEnd::Applied, "c");
    assert_eq!(around.asked.lock().expect("asked").len(), 1, "c");
    let keys = real.keys();
    assert!(!keys.contains(&look(1)), "c: {keys:?}");
    assert!(
        !keys.iter().any(|key| key.starts_with("bench:")),
        "c: {keys:?}"
    );
    let built = around.built.lock().expect("built");
    let built = built.last().expect("a build");
    assert!(
        built.faults.is_empty() && built.told.is_empty(),
        "c: {built:?}"
    );
}

#[test]
fn t45_the_user_saves_during_a_look() {
    let mut real = two_pointers();
    let (decisions, around) = real.ready(2);
    let hand = Hand::of(real.w(), Arc::default());
    let dreams = Arc::clone(&real.w().dreams);
    let saves = move || {
        // Both would wait for a lock that the night still held.
        let _ = dreams.status();
        hand.does(Action::Edit, |files| {
            files.edit(&at(PTR), |node| node.body.push_str("Mine.\n"));
        });
    };
    *around.during.lock().expect("during") = Some(Box::new(saves));
    real.begin();
    let end = real.commit(decisions, &around).expect("the night");
    assert_eq!(end, NightEnd::Applied);
    assert_eq!(
        around.asked.lock().expect("asked").len(),
        1,
        "looked at once"
    );
    let (keys, state) = (real.keys(), real.state());
    let hidden = |node: &str| format!("bench:{node}:stale:{}", day_text(1));
    assert!(keys.contains(&hidden(PTR2)), "{keys:?}");
    assert!(!keys.contains(&hidden(PTR)), "its file changed: {keys:?}");
    let gone: Vec<_> = state.nodes[&id(PTR)].gone.0.iter().collect();
    assert_eq!(gone, [&day(0)], "the look before this one");
    let files = real.files();
    let body = &files.node(&at(PTR)).body;
    assert!(body.ends_with("Mine.\n"), "the user's save");
}
