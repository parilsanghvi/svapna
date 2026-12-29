//! Two dream runs and what writes for them.

use svapna_memory::{Change as Edit, CommitId, MemoryError, Moved, RunWriteError, WriteInputs};
use svapna_store::RunId;

use crate::h::node;
use crate::nodes::{N_DREAM, with_line};
use crate::own::{ADDED, set, user_root};
use crate::tools::{Repo, ZERO};

pub const R: &str = "019b4a5c-7e00-7a31-8f0e-2d4c6b8a9e01";
pub const R2: &str = "019b4f82-d400-7c02-b1a2-93847566aabb";

pub fn run_id(text: &str) -> RunId {
    RunId::parse(text).expect("a run id")
}

/// The same memory as [`node`] gives, as a dream writes it (V2.5 D3 CK9).
pub fn dreamt(id: &str, text: &str) -> String {
    let file = with_line(&node(id, text), "v", "v = 2\n");
    let author = "author = \"dream\"\nmodel = \"model-a\"\ndreamLogic = \"1\"\n";
    let file = with_line(&file, "author", author);
    let (_, evidence) = N_DREAM.split_once("[[evidence]]").expect("evidence");
    let (evidence, _) = evidence.split_once("+++").expect("the closing line");
    let evidence = evidence.replace("\"repo\"", "\"userTyped\"");
    file.replacen("\n+++\n", &format!("\n[[evidence]]{evidence}+++\n"), 1)
}

/// One new benched memory of a dream's.
pub fn one_dreamt(text: &str) -> Vec<Edit> {
    vec![set(ADDED, dreamt("33333333", text))]
}

/// The same, and a new time on the user's node and root, which a dream may give them.
pub fn three_dreamt(text: &str) -> Vec<Edit> {
    let later = |file: &str| with_line(file, "updated", "updated = \"2026-12-18T10:00:01Z\"\n");
    vec![
        set(ADDED, dreamt("33333333", text)),
        set(ZERO, later(&node("00000000", "NODE-TEXT-30 zero"))),
        set("user/root.md", later(&user_root())),
    ]
}

impl Repo {
    /// One write by the run [`R`] on this commit.
    pub fn run_on(&self, base: CommitId, changes: &[Edit]) -> Result<CommitId, RunWriteError> {
        let inputs = WriteInputs::default();
        self.repo.write_run(changes, base, &inputs, &run_id(R))
    }

    /// The same on the trusted commit, which must work.
    pub fn ran(&self, changes: &[Edit]) -> CommitId {
        self.run_on(self.at(), changes).expect("the run's write")
    }
}

/// The error of a write that `live` didn't move for, or may have.
pub fn failed(what: &str, got: Result<CommitId, RunWriteError>, moved: Moved) -> MemoryError {
    let failed = got.expect_err(what);
    assert_eq!(failed.moved, moved, "{what}: {failed:?}");
    failed.error
}
