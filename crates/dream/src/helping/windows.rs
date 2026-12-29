//! The tasks before and after a dream, or a day without one, and what cuts them short (V2.5 D8 WO2, WO3, WO4).

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use svapna_memory::Date;
use svapna_store::ProjectId;

use super::numbers::{AFTER, BEFORE, WAIT_DAYS};
use super::rates::{Rate, is_drop};
use super::records::{Dream, Records, Task, touches};

/// Why the tasks after a dream can't be compared with those before it, in the spec's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Cut {
    Dream,
    Model,
    Prompt,
    Thinking,
    Logic,
    User,
}

impl Cut {
    pub(super) const ALL: [Self; 6] = [
        Self::Dream,
        Self::Model,
        Self::Prompt,
        Self::Thinking,
        Self::Logic,
        Self::User,
    ];

    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Dream => "another dream",
            Self::Model => "another model",
            Self::Prompt => "another system prompt",
            Self::Thinking => "another thinking level",
            Self::Logic => "new logic",
            Self::User => "the user",
        }
    }
}

/// One rate's window.
#[derive(Debug, Clone)]
pub(super) enum View<'a> {
    /// Both sides have all their tasks.
    Full {
        before: Vec<&'a Task>,
        after: Vec<&'a Task>,
    },
    /// Something else changed after so many tasks.
    Cut { after: usize, by: Cut },
    /// Tasks are missing, or some wait for their label.
    Filling {
        before: usize,
        after: usize,
        waiting: usize,
    },
}

/// How many tasks after a dream or a day come before the first thing that cuts them short, when, and what.
type Cause = Option<(usize, SystemTime, Cut)>;

/// A dream that promoted something, in one project it touched.
pub(super) struct Block<'a> {
    /// Its place among the dreams.
    pub(super) nth: usize,
    pub(super) dream: &'a Dream,
    pub(super) project: &'a ProjectId,
    /// For each rate; none for one that the project has no tests for.
    pub(super) views: [Option<View<'a>>; 2],
}

/// A task as it stands at one step of the ledger.
struct Known<'a> {
    task: &'a Task,
    /// How many dreams were there when it started.
    dreams: usize,
    waits: bool,
}

const DAY: Duration = Duration::from_hours(24);

fn is_full(view: &View<'_>) -> bool {
    matches!(view, View::Full { .. })
}

impl Records {
    /// Whether the project has tests that anything is compared by.
    pub(super) fn has_tests(&self, project: &ProjectId) -> bool {
        let mut tasks = self.tasks.get(project).into_iter().flatten();
        tasks.any(|task| task.had.as_ref().is_some_and(|had| had.gate))
    }

    /// The windows of every dream that promoted something, oldest first, then by project.
    pub(super) fn blocks(&self) -> Vec<Block<'_>> {
        let mut open: Vec<(usize, &ProjectId, [Option<View<'_>>; 2])> = Vec::new();
        let mut done: BTreeMap<(usize, &ProjectId), [Option<View<'_>>; 2]> = BTreeMap::new();
        let all = self.projects();
        for step in 0..self.steps.len() {
            for (at, dream) in self.dreams.iter().enumerate() {
                if dream.since != step {
                    continue;
                }
                let projects = all.iter().copied();
                let projects = projects.filter(|project| dream.promoted_in(project));
                open.extend(projects.map(|project| (at, project, [None, None])));
            }
            let mut known: BTreeMap<&ProjectId, Vec<Known<'_>>> = BTreeMap::new();
            open.retain_mut(|(at, project, views)| {
                let tasks = known
                    .entry(*project)
                    .or_insert_with(|| self.known(project, step));
                let (before, after): (Vec<_>, Vec<_>) =
                    tasks.iter().partition(|known| known.dreams <= *at);
                let cause = self.cause_after(*at, step, project, (&before, &after));
                for (rate, view) in Rate::BOTH.into_iter().zip(views.iter_mut()) {
                    // A window that was full or cut once stays as it was.
                    if !matches!(view, Some(View::Full { .. } | View::Cut { .. })) {
                        *view = Some(look(rate, &before, &after, cause));
                    }
                }
                let is_done = views
                    .iter()
                    .all(|view| matches!(view, Some(View::Full { .. } | View::Cut { .. })));
                if is_done {
                    done.insert((*at, *project), std::mem::take(views));
                }
                !is_done
            });
        }
        done.extend(
            open.into_iter()
                .map(|(at, project, views)| ((at, project), views)),
        );
        let blocks = done.into_iter().map(|((at, project), mut views)| {
            if !self.has_tests(project) {
                views[0] = None;
            }
            Block {
                nth: at,
                dream: &self.dreams[at],
                project,
                views,
            }
        });
        blocks.collect()
    }

    /// The project's ended tasks as the ledger had them at `step`, in the order they started, without those that no window has.
    fn known(&self, project: &ProjectId, step: usize) -> Vec<Known<'_>> {
        let now = self.steps.get(step);
        let is_over = |seen: SystemTime| {
            let waited = now.and_then(|now| now.duration_since(seen).ok());
            waited.is_some_and(|waited| waited > DAY * u32::try_from(WAIT_DAYS).unwrap_or(u32::MAX))
        };
        let tasks = self.tasks.get(project).into_iter().flatten();
        let tasks = tasks.filter(|task| task.since <= step);
        tasks
            .filter_map(|task| {
                if task.label.is_some_and(|(_, since)| since <= step) {
                    let dreams = task.had.as_ref()?.dreams?;
                    return Some(Known {
                        task,
                        dreams,
                        waits: false,
                    });
                }
                if task.seen.is_none_or(is_over) {
                    return None;
                }
                let earlier = |dream: &&Dream| dream.since <= step && dream.time < task.started;
                Some(Known {
                    task,
                    dreams: self.dreams.iter().filter(earlier).count(),
                    waits: true,
                })
            })
            .collect()
    }

    /// The first thing that cuts the tasks after the dream `at` short (WO3).
    fn cause_after(
        &self,
        at: usize,
        step: usize,
        project: &ProjectId,
        (before, after): (&[&Known<'_>], &[&Known<'_>]),
    ) -> Cause {
        let own = &self.dreams[at];
        let later = self.dreams.iter().enumerate().skip(at + 1);
        let later = later.filter(|(_, dream)| dream.since <= step);
        let dreams = later.flat_map(|(later, dream)| {
            let place = after.iter().position(|known| known.dreams > later);
            let place = place.unwrap_or(after.len());
            let other = dream.promoted_in(project).then_some(Cut::Dream);
            let logic = (dream.logic != own.logic).then_some(Cut::Logic);
            let causes = other.into_iter().chain(logic);
            causes.map(move |cut| (place, dream.time, cut))
        });
        let users = self.users(step, project, after, |change| change.0 > own.time);
        let first = dreams.chain(users).chain(setting(before, after));
        first.min()
    }

    /// The user's changes that `counts` says come after, each with the tasks before it.
    fn users(
        &self,
        step: usize,
        project: &ProjectId,
        after: &[&Known<'_>],
        counts: impl Fn((SystemTime, &Date)) -> bool,
    ) -> Vec<(usize, SystemTime, Cut)> {
        let own = self.changes.iter().filter(|change| {
            change.since <= step
                && change.scopes.iter().any(|scope| touches(scope, project))
                && counts((change.time, &change.day))
        });
        let own = own.map(|change| {
            let place = after
                .iter()
                .position(|known| known.task.started >= change.time);
            (place.unwrap_or(after.len()), change.time, Cut::User)
        });
        own.collect()
    }

    /// Whether each day without a promotion that counts saw a drop, for one project (WO4).
    pub(super) fn quiet_days(&self, project: &ProjectId) -> Vec<bool> {
        let Some(last) = self.steps.len().checked_sub(1) else {
            return Vec::new();
        };
        let known = self.known(project, last);
        let has_tests = self.has_tests(project);
        let mut found = Vec::new();
        let mut from: Option<Date> = None;
        for day in self.days.get(project).into_iter().flatten() {
            if from.as_ref().is_some_and(|from| day < from) {
                continue;
            }
            let (before, after): (Vec<_>, Vec<_>) =
                known.iter().partition(|known| known.task.day <= *day);
            let cause = self.cause_after_day(day, last, project, (&before, &after));
            let (mut counts, mut fell) = (false, false);
            for rate in Rate::BOTH {
                if rate == Rate::PassedFirst && !has_tests {
                    continue;
                }
                let view = look(rate, &before, &after, cause);
                let View::Full { before, after } = view else {
                    continue;
                };
                if self.has_promotion(project, before.iter().chain(&after)) {
                    continue;
                }
                counts = true;
                fell |= is_drop(good(rate, &before), good(rate, &after));
                from = from.max(after.last().map(|task| task.day.clone()));
            }
            if counts {
                found.push(fell);
            }
        }
        found
    }

    fn cause_after_day(
        &self,
        day: &Date,
        step: usize,
        project: &ProjectId,
        (before, after): (&[&Known<'_>], &[&Known<'_>]),
    ) -> Cause {
        let is_later = |dream: &&Dream| dream.day > *day;
        let known = self.dreams.iter().rfind(|dream| !is_later(dream));
        let known = known.or(self.dreams.first()).map(|dream| dream.logic);
        let later = self.dreams.iter().filter(is_later);
        let logic = later.filter(|dream| Some(dream.logic) != known);
        let logic = logic.map(|dream| {
            let place = after
                .iter()
                .position(|known| known.task.started >= dream.time);
            (place.unwrap_or(after.len()), dream.time, Cut::Logic)
        });
        let users = self.users(step, project, after, |change| change.1 > day);
        logic.chain(users).chain(setting(before, after)).min()
    }

    /// Whether a dream promoted something in the project between the first and the last of `tasks`.
    fn has_promotion<'t>(
        &self,
        project: &ProjectId,
        tasks: impl Iterator<Item = &'t &'t Task>,
    ) -> bool {
        let places = tasks.filter_map(|task| task.had.as_ref()?.dreams);
        let places: Vec<usize> = places.collect();
        let (first, last) = (places.iter().min(), places.iter().max());
        let between = first.zip(last).map(|(first, last)| *first..*last);
        let between = between.and_then(|between| self.dreams.get(between));
        between.is_some_and(|dreams| dreams.iter().any(|dream| dream.promoted_in(project)))
    }
}

/// The first task after that had another model, system prompt or thinking level than the last one before.
fn setting(before: &[&Known<'_>], after: &[&Known<'_>]) -> Vec<(usize, SystemTime, Cut)> {
    let known = |known: &&Known<'_>| known.task.had.is_some() && !known.waits;
    let last = before.iter().rfind(|one| known(one));
    let Some(last) = last.and_then(|last| last.task.had.as_ref()) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (place, one) in after.iter().enumerate().filter(|(_, one)| known(one)) {
        let Some(had) = &one.task.had else {
            continue;
        };
        let differs = [
            (had.model != last.model, Cut::Model),
            (had.prompt != last.prompt, Cut::Prompt),
            (had.thinking != last.thinking, Cut::Thinking),
        ];
        let differs = differs.into_iter().filter(|(differs, _)| *differs);
        found.extend(differs.map(|(_, cut)| (place, one.task.started, cut)));
        if !found.is_empty() {
            break;
        }
    }
    found
}

/// How many of the tasks are good.
pub(super) fn good(rate: Rate, tasks: &[&Task]) -> usize {
    tasks
        .iter()
        .filter(|task| rate.of(task) == Some(true))
        .count()
}

/// One rate's window among the tasks before and after (WO2).
fn look<'a>(rate: Rate, before: &[&Known<'a>], after: &[&Known<'a>], cause: Cause) -> View<'a> {
    let end = cause.map_or(after.len(), |(place, ..)| place);
    let (mut first, waits_before) = count(rate, before.iter().rev(), BEFORE);
    let (last, waits_after) = count(rate, after[..end].iter(), AFTER);
    first.reverse();
    let waiting = waits_before + waits_after;
    match cause {
        _ if waiting == 0 && first.len() == BEFORE && last.len() == AFTER => View::Full {
            before: first,
            after: last,
        },
        Some((_, _, by)) if waiting == 0 && last.len() < AFTER => View::Cut {
            after: last.len(),
            by,
        },
        _ => View::Filling {
            before: first.len(),
            after: last.len(),
            waiting,
        },
    }
}

/// The first `most` tasks that count for the rate, and how many on the way there wait for their label.
fn count<'a, 'k>(
    rate: Rate,
    tasks: impl Iterator<Item = &'k &'k Known<'a>>,
    most: usize,
) -> (Vec<&'a Task>, usize)
where
    'a: 'k,
{
    let (mut found, mut waiting) = (Vec::new(), 0);
    for known in tasks {
        if found.len() == most {
            break;
        }
        if known.waits {
            waiting += 1;
        } else if rate.of(known.task).is_some() {
            found.push(known.task);
        }
    }
    (found, waiting)
}

impl Block<'_> {
    /// Whether one of its rates is full.
    pub(super) fn is_full(&self) -> bool {
        self.views.iter().flatten().any(is_full)
    }

    /// Whether none is full and one was cut short.
    pub(super) fn is_cut(&self) -> bool {
        let mut views = self.views.iter().flatten();
        !self.is_full() && views.any(|view| matches!(view, View::Cut { .. }))
    }

    /// Whether one of its rates fell by enough.
    pub(super) fn fell(&self) -> bool {
        let views = Rate::BOTH.into_iter().zip(&self.views);
        views.into_iter().any(|(rate, view)| match view {
            Some(View::Full { before, after }) => is_drop(good(rate, before), good(rate, after)),
            _ => false,
        })
    }
}
