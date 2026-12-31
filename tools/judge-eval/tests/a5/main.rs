//! A5: the tool that measures Auto mode's judge, on fakes, a paused clock and temp folders; no network, no real key (docs/specs/a5-judge-eval-tests.md).
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

mod support;

mod cases;
mod claude_bar;
mod claude_cli;
mod claude_money;
mod claude_round;
mod cli;
mod count;
mod play;
mod tune;
