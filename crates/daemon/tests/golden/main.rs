//! D11's tests of the golden set and its runner (T-D11-01 to 49), written by the test agent from d11-golden-set-tests.md: a stub answers in place of every model, on homes below the target folder; never the real home, key or network.

#[path = "../../examples/golden/args.rs"]
mod args;
#[path = "../../examples/golden/build.rs"]
mod build;
#[path = "../../examples/golden/judge.rs"]
mod judge;
#[path = "../../examples/golden/lab.rs"]
mod lab;
#[path = "../../examples/golden/matching.rs"]
mod matching;
#[path = "../../examples/golden/nights.rs"]
mod nights;
#[path = "../../examples/golden/pass.rs"]
mod pass;
#[path = "../../examples/golden/pipe.rs"]
mod pipe;
#[path = "../../examples/golden/proof.rs"]
mod proof;
#[path = "../../examples/golden/recording.rs"]
mod recording;
#[path = "../../examples/golden/report.rs"]
mod report;
#[path = "../../examples/golden/run.rs"]
mod run;
#[path = "../../examples/golden/scan.rs"]
mod scan;
#[path = "../../examples/golden/set.rs"]
mod set;
#[path = "../../examples/golden/tongue.rs"]
mod tongue;
#[path = "../../examples/golden/wire.rs"]
mod wire;

mod mini;
mod rig;
mod stub;

mod a_set;
mod b_matcher;
mod c_judge;
mod d_rule;
mod e_replay;
mod f_rows;
mod g_real;
mod h_live;
mod i_limit;
#[expect(
    clippy::type_complexity,
    reason = "a case's rows stay together, as in its table"
)]
mod j_claude;
mod j_proof;
mod k_judged;
