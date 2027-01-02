//! Plan mode (b7): what runs in it, and what the model is told of it.

use crate::tools::outside_tools::{CALL_TOOL, FIND_TOOL};
use crate::tools::{
    FINISH_TASK, LIST, MEMORY_APPLIED, MEMORY_OPEN, PROPOSE_PLAN, READ_FILE, RUN_SHELL, SEARCH,
};

/// The stored-only field of a `planProposed` record: the call that proposed it.
pub const CALL_FIELD: &str = "callId";

/// The note where Plan begins (PL1).
pub const BEGAN_NOTE: &str = "[svapna harness note, not from the user] This chat is in Plan mode from here on. Read what you need and work out what to do, but change nothing: file edits are refused, and every command asks the user first. When you know what to do, call propose_plan with the whole plan. That ends your turn, and the user reads the plan. If the request needs no change, answer it as usual.";

/// The note where Plan ends (PL1).
pub const ENDED_NOTE: &str =
    "[svapna harness note, not from the user] This chat is no longer in Plan mode.";

/// What stands in the history for an accepted plan (PL5, PL7).
pub const ACCEPTED_NOTE: &str =
    "[svapna harness note, not from the user] The user accepted this plan. Carry it out now.";

/// The result of a tool that Plan refuses (MD2).
pub const REFUSED: &str = "This chat is in Plan mode, so nothing may be changed now. Work out what to do and propose it with propose_plan.";

/// The result of `propose_plan` outside Plan (PL1).
pub const NOT_IN_PLAN: &str =
    "This chat is not in Plan mode, so there is no plan to propose. Carry on with the task.";

/// The result of the call that proposed the plan (PL2).
pub const SHOWN: &str = "The plan is shown to the user.";

/// The result of every other call of its turn (PL2).
pub const NOT_RUN: &str = "Not run, because a plan was proposed.";

/// Whether a tool may run or ask in Plan; every other one is refused (MD2, MD3).
#[must_use]
pub fn may_run(tool: &str) -> bool {
    matches!(
        tool,
        READ_FILE
            | LIST
            | SEARCH
            | MEMORY_OPEN
            | MEMORY_APPLIED
            | FIND_TOOL
            | CALL_TOOL
            | RUN_SHELL
            | PROPOSE_PLAN
            | FINISH_TASK
    )
}
