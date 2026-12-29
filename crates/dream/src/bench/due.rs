//! When a memory on the bench may go live, and when it has waited too long (V2.5 D5 BE2, BE4, BE7).

use std::collections::BTreeSet;

use svapna_memory::Date;

use crate::labels::after;
use crate::numbers::{BEHAVIOR_BENCH_DAYS, BENCH_DAYS, DAYS_TO_ASK_AGAIN, LAST_DAYS, LONGEST};
use crate::reading::Kind;

/// How many active days a memory of this kind waits.
#[must_use]
pub const fn days_on_bench(kind: Kind) -> usize {
    match kind {
        Kind::Behavior => BEHAVIOR_BENCH_DAYS,
        Kind::Preference | Kind::Convention | Kind::Pointer | Kind::AiFailure => BENCH_DAYS,
    }
}

/// The day with whose end the wait is over, of a memory benched on `since`; `ended` are the active days that were over when the run began.
#[must_use]
pub fn due_on(since: &Date, kind: Kind, ended: &BTreeSet<Date>) -> Option<Date> {
    nth_after(since, days_on_bench(kind), ended)
}

/// Whether a contradiction that nobody could judge on `first` is asked about again.
#[must_use]
pub fn is_asked_again(first: &Date, ended: &BTreeSet<Date>) -> bool {
    nth_after(first, DAYS_TO_ASK_AGAIN, ended).is_some()
}

/// Whether one that began to wait on `from` is dropped tonight, a full week after the note of `warned` named it.
#[must_use]
pub fn is_over(from: &Date, warned: Option<&Date>, tonight: &Date) -> bool {
    let is_told = warned.is_some_and(|warned| after(warned, LAST_DAYS) <= *tonight);
    is_told && after(from, LONGEST) < *tonight
}

/// Whether tonight's note names it as in its last week.
#[must_use]
pub fn is_last_week(from: &Date, tonight: &Date) -> bool {
    after(from, LONGEST - LAST_DAYS) < *tonight
}

fn nth_after(since: &Date, count: usize, ended: &BTreeSet<Date>) -> Option<Date> {
    let later = ended.iter().filter(|day| *day > since);
    later.take(count).nth(count - 1).cloned()
}
