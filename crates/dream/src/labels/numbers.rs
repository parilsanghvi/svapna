//! The numbers of D2 (I); those of git's own questions are in the store's `git::history`.

use std::time::Duration;

/// How many active days after a task's end close its window (W2).
pub(super) const ACTIVE_DAYS: usize = 3;

/// How many calendar days after a task's end close its window at the latest (W2).
pub(super) const CALENDAR_DAYS: u32 = 14;

/// How many more calendar days a chat that isn't read holds a label back (W4).
pub(super) const UNREAD_DAYS: u32 = 14;

/// What all git looks of one run may take together (GE12).
pub(super) const RUN_LIMIT: Duration = Duration::from_mins(5);

/// How many letters or digits make a line one with text (GE7, GE9, OV1).
pub(super) const TEXT: usize = 3;

/// How many make lines long enough to be sure (GE8, GE9).
pub(super) const SURE: usize = 12;

/// The most questions for one part (OV4).
pub(super) const QUESTIONS: usize = 20;
