//! What the numbers about dreaming go by; constants, not settings (V2.5 D8 WO, SH).

/// How many tasks before a dream are compared.
pub(super) const BEFORE: usize = 30;
/// How many after it.
pub(super) const AFTER: usize = 20;
/// The points by which a rate has to fall.
pub(super) const DROP: i64 = 25;
/// Under how many tasks a project's own rate says nothing.
pub(super) const FEW: usize = AFTER;
/// How many days a task may wait for its label before it no longer counts.
pub(super) const WAIT_DAYS: u64 = BEFORE as u64;
/// How many windows the user sees.
pub(super) const SHOWN: usize = 10;
/// Under how many of either the user sees no drops.
pub(super) const LEAST: usize = 5;
