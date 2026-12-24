//! The numbers of D2 (I).

/// How many active days after a task's end close its window (W2).
pub(super) const ACTIVE_DAYS: usize = 3;

/// How many calendar days after a task's end close its window at the latest (W2).
pub(super) const CALENDAR_DAYS: u32 = 14;

/// How many more calendar days a chat that isn't read holds a label back (W4).
pub(super) const UNREAD_DAYS: u32 = 14;
