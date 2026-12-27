//! The harness's git runner, which lives in `svapna-store` (M1 G1).

pub(crate) use svapna_store::git::run::{
    At, CLONE_TIMEOUT, Call, Git, GitFail, Out, READ_TIMEOUT, WRITE_TIMEOUT, beside, parse_version,
    slowest_in, starts,
};
