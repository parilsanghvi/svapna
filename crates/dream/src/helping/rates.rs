//! The two rates, and how one of them falls (V2.5 D8 WO1, WO4).

use super::numbers::{AFTER, BEFORE, DROP};
use super::records::Task;
use crate::change::Label;

/// One of the two rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rate {
    PassedFirst,
    NotCorrected,
}

impl Rate {
    pub(super) const BOTH: [Self; 2] = [Self::PassedFirst, Self::NotCorrected];

    /// Whether the task is good in it; none when it doesn't count.
    pub(super) fn of(self, task: &Task) -> Option<bool> {
        let ((label, _), had) = (task.label?, task.had.as_ref()?);
        if had.unread {
            return None;
        }
        match self {
            Self::PassedFirst => {
                let counts = matches!(
                    label,
                    Label::PassedFirst | Label::PassedAfterRetry | Label::Corrected | Label::Failed
                );
                (had.gate && counts).then_some(label == Label::PassedFirst)
            }
            Self::NotCorrected => {
                let counts = !matches!(label, Label::Abandoned | Label::Discarded);
                counts.then_some(label != Label::Corrected)
            }
        }
    }
}

/// How many of a set of tasks are good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Share {
    /// The good ones.
    pub n: usize,
    /// All that count.
    pub of: usize,
}

const fn whole(count: usize) -> i64 {
    count.cast_signed() as i64
}

impl Share {
    pub(super) fn of(tasks: impl IntoIterator<Item = bool>) -> Self {
        let (mut n, mut of) = (0, 0);
        for is_good in tasks {
            n += usize::from(is_good);
            of += 1;
        }
        Self { n, of }
    }

    /// Whole percent, a half goes up; 0 for no task at all.
    #[must_use]
    pub fn percent(self) -> usize {
        (200 * self.n + self.of)
            .checked_div(2 * self.of)
            .unwrap_or_default()
    }
}

/// By how much a rate fell, exactly: a part of `BEFORE` times `AFTER`.
fn fall(before: usize, after: usize) -> i64 {
    whole(before * AFTER) - whole(after * BEFORE)
}

/// Whether it fell by as much as a dream would have to answer for.
pub(super) fn is_drop(before: usize, after: usize) -> bool {
    100 * fall(before, after) >= DROP * whole(BEFORE * AFTER)
}

/// The fall in points with one decimal; a minus means it got better.
pub(super) fn drop_text(before: usize, after: usize) -> String {
    let (fell, whole) = (fall(before, after), whole(BEFORE * AFTER));
    let tenths = (2000 * fell.abs() + whole) / (2 * whole);
    let sign = if fell < 0 { "-" } else { "" };
    format!("{sign}{}.{}", tenths / 10, tenths % 10)
}
