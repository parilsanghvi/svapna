//! Two dream runs and what writes for them.

use svapna_memory::{Change as Edit, CommitId, MemoryError, Moved, RunWriteError, WriteInputs};
use svapna_store::RunId;

use crate::tools::Repo;

pub const R: &str = "019b4a5c-7e00-7a31-8f0e-2d4c6b8a9e01";
pub const R2: &str = "019b4f82-d400-7c02-b1a2-93847566aabb";

pub fn run_id(text: &str) -> RunId {
    RunId::parse(text).expect("a run id")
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
