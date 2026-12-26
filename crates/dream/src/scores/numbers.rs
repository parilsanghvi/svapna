//! What use, time and harm do to a memory's score, in thousandths of a point; constants, not settings (V2.5 D7 NU1).

/// At a promotion, a restore and first sight.
pub(crate) const FIRST_SCORE: u32 = 50_000;
/// For a declared memory in a task whose checks passed the first time.
pub(super) const PASSED: i64 = 5_000;
/// For one in a task the user reviewed and took.
pub(super) const REVIEWED: i64 = 2_000;
/// For either when the memory stood in the task's root slot.
pub(super) const IN_ROOT: i64 = 1_000;
/// What a day of work takes from a preference or a behavior.
pub(super) const SLOW_DECAY: u32 = 250;
/// What it takes from any other kind; in the root both are halved.
pub(super) const DECAY: u32 = 500;
/// For the task that blames it, from the second one on.
pub(super) const BLAMED: i64 = -10_000;
/// What a task costs in all when the user's words in it contradict the memory.
pub(super) const CONTRADICTED: i64 = -25_000;
/// Under it a memory leaves the root and is about to be deleted.
pub(super) const LINE: u32 = 20_000;
/// The least a memory has once something saved it.
pub(super) const RESCUED: u32 = 35_000;
/// The active days before a deletion.
pub(super) const LAST_DAYS: usize = 30;
/// The looks in a row that have to find none of a memory's code.
pub(super) const LOOKS: usize = 2;
/// The occasions that make a memory's confidence high.
pub(super) const SURE_SOURCES: usize = 3;
/// How many active days old the newest of them may be.
pub(super) const SURE_DAYS: usize = 60;
