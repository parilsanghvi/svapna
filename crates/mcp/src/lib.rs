//! The outside tool servers the user added, and their keys (V2.6 MCP1): the list file, its record, the split keys and what is checked on entry. Then the connections to them (V2.6 MCP2): programs started for a chat, services talked to for a task, their tool lists and calls.

mod book;
mod build;
mod check;
mod fault;
mod file;
mod find;
mod hides;
mod kept;
pub mod kept_result;
mod link;
mod lists;
mod live;
mod parts;
mod program;
mod record;
mod server;
mod service;
mod signin;
mod tools;

pub use book::{ReadyServer, ReadySetup, StatusListener, ToolServerBook, ToolServerError};
#[cfg(feature = "test-support")]
pub use book::{Step, StepHook};
pub use check::{Refused, is_hidden, is_on_this_pc, with_codes};
pub use fault::{CallFailure, Fault, MAX_SERVER_TEXT_CHARS};
pub use find::{Candidate, answer, rank};
pub use hides::blank_out;
pub use link::{LeftOut, Part, ToolResult};
pub use live::{Found, Limits, ListListener, Prepared, Shown, ToolConnections, Who};
pub use program::{Answer, NamedFile, ProgramPlace, StartFiles, StartGate};
pub use server::sha256_hex;
pub use signin::{Around, Clock, Lookup};
pub use tools::{Tool, ToolList};
