//! Shell execution (P2.3): one command in a fresh Git Bash or PowerShell, in the chat's workspace, inside Job Objects, with no input, a time limit, svapna's keys kept out and its output redacted, cleaned and cut.

mod cmdline;
mod env;
mod find;
mod mounts;
mod output;
mod run;

pub use cmdline::{CommandRefusal, MAX_COMMAND_LINE, check_command};
pub use env::{HeldKeys, environment, redaction_values};
pub use find::{GitBash, Shell, ShellLocatorInputs, git_bash_install};
pub use mounts::{Mount, Mounts, parse_fstab, read_mounts};
pub use output::{
    CHECK_MAX_CHARS, CHECK_PART_CHARS, Hides, LOG_MAX_BYTES, LOG_PART_BYTES, MODEL_MAX_BYTES,
    MODEL_MAX_CHARS, MODEL_PART_BYTES, MODEL_PART_CHARS, NO_OUTPUT, cut_marker,
};
pub use run::{
    AgentJob, CheckRun, INTERRUPTED, KEYS_UNREADABLE, LEFTOVERS_NOTE, LOSSY_NOTE, RunRequest,
    ShellRun, StartRefusal, Timeout, cut_timeout_note, run, run_check, timeout_message,
};
pub(crate) use run::{display_command, flat_line, redact_command, redact_held};
