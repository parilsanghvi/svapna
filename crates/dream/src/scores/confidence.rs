//! How sure svapna is of a memory; worked out when it is shown, never stored (V2.5 D7 RP3).

use std::collections::BTreeSet;

use svapna_memory::Date;

use super::numbers::{SURE_DAYS, SURE_SOURCES};
use crate::change::Origin;
use crate::state::Source;

/// The three levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// It is contradicted, or rests on one source that isn't a rule the user stated.
    Low,
    /// Everything else.
    Medium,
    /// It has several sources, a new one among them, and nothing against it.
    High,
}

impl Level {
    /// Its word.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// What a memory rests on.
#[derive(Debug, Clone, Copy)]
pub struct Rests<'a> {
    /// Its sources.
    pub sources: &'a [Source],
    /// The newest day on which the user contradicted it.
    pub against: Option<&'a Date>,
    /// Whether the user stated it as a rule.
    pub stated: bool,
    /// Whether the user wrote it.
    pub by_user: bool,
}

/// The level on `today`; `worked` are the days on which its project was worked on.
#[must_use]
pub fn confidence(rests: Rests<'_>, worked: &BTreeSet<Date>, today: &Date) -> Level {
    let Rests {
        sources,
        against,
        stated,
        by_user,
    } = rests;
    if by_user {
        return Level::Medium;
    }
    let typed = sources.iter().filter(|one| one.origin == Origin::Typed);
    let last_typed = typed.map(|one| &one.day).max();
    if against.is_some_and(|against| last_typed.is_none_or(|typed| against >= typed)) {
        return Level::Low;
    }
    let tasks: BTreeSet<_> = sources.iter().filter_map(|one| one.task.as_ref()).collect();
    let alone = sources.iter().filter(|one| one.task.is_none()).count();
    let count = tasks.len() + alone;
    if count == 1 && !stated {
        return Level::Low;
    }
    let newest = sources.iter().map(|one| &one.day).max();
    let is_new = newest.is_some_and(|newest| {
        let since = worked.iter().filter(|day| *day > newest && *day <= today);
        since.count() <= SURE_DAYS
    });
    if count >= SURE_SOURCES && is_new {
        Level::High
    } else {
        Level::Medium
    }
}
