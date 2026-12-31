//! The outside tool servers the user added, and their keys (V2.6 MCP1): the list file, its record, the split keys and what is checked on entry. Then the connections to them (V2.6 MCP2): programs started for a chat, services talked to for a task, their tool lists and calls.

mod book;
mod build;
mod check;
mod fault;
mod file;
mod kept;
mod link;
mod lists;
mod live;
mod program;
mod record;
mod server;
mod service;
mod tools;

pub use book::{ReadyServer, ReadySetup, StatusListener, ToolServerBook, ToolServerError};
#[cfg(feature = "test-support")]
pub use book::{Step, StepHook};
pub use check::Refused;
pub use fault::{CallFailure, Fault, MAX_SERVER_TEXT_CHARS};
pub use link::{LeftOut, Part, ToolResult};
pub use live::{Found, Limits, ListListener, Prepared, Shown, ToolConnections, Who};
pub use program::{Answer, NamedFile, ProgramPlace, StartFiles, StartGate};
pub use tools::{Tool, ToolList};
