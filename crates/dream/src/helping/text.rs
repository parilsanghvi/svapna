//! The report for us, and the smaller answer for the user (V2.5 D8 SH).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use svapna_memory::NodeId;
use svapna_store::ProjectId;

use super::numbers::{AFTER, BEFORE, FEW, LEAST, SHOWN};
use super::rates::{Rate, Share, drop_text, is_drop};
use super::records::{Dream, Records, Task};
use super::windows::{Block, Cut, View, good};

const NO_TESTS: &str = "no tests to compare";

impl Rate {
    const fn name(self) -> &'static str {
        match self {
            Self::PassedFirst => "passed the first time",
            Self::NotCorrected => "not corrected",
        }
    }
}

/// What the user sees of it (SH3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// The newest windows that are full for one rate at least, newest first, then by project.
    pub windows: Vec<Window>,
    /// How many dreams have such a window.
    pub compared: usize,
    /// How many windows were cut short.
    pub cut: usize,
    /// How many aren't full yet.
    pub filling: usize,
    /// The drops after a dream, and those after a day without a promotion; none when there are too few of either.
    pub drops: Option<(Share, Share)>,
}

/// One dream in one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// The run.
    pub run: String,
    /// When, RFC 3339 in UTC.
    pub at: String,
    /// The project.
    pub project: ProjectId,
    /// Tasks that passed the first time.
    pub passed_first: Compared,
    /// Tasks the user didn't correct.
    pub not_corrected: Compared,
}

/// One rate before and after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compared {
    /// Both sides.
    Rates {
        /// The tasks before.
        before: Share,
        /// Those after.
        after: Share,
    },
    /// There aren't enough tasks.
    TooFew,
    /// The project has no tests.
    NoTests,
}

impl Records {
    /// Everything that is known, as text; the same bytes for the same ledger.
    #[must_use]
    pub fn report(&self) -> String {
        let promoted = self
            .dreams
            .iter()
            .filter(|dream| !dream.promoted.is_empty());
        let mut out = format!(
            "dreams that changed memory: {}, that promoted something: {}; tasks with a final label: {}\n",
            self.dreams.len(),
            promoted.count(),
            self.labels
        );
        for project in self.projects() {
            let _ = write!(out, "\nproject {project}\n");
            for rate in Rate::BOTH {
                let _ = writeln!(out, "  {}: {}", rate.name(), self.whole_rate(project, rate));
            }
        }
        let blocks = self.blocks();
        for block in &blocks {
            let Dream { run, at, .. } = block.dream;
            let _ = write!(out, "\ndream {run} {at} project {}\n", block.project);
            for (rate, view) in Rate::BOTH.into_iter().zip(&block.views) {
                write_view(&mut out, rate, view.as_ref(), block.dream);
            }
        }
        out.push_str("\nin all\n");
        for (at, rate) in Rate::BOTH.into_iter().enumerate() {
            let views = blocks.iter().filter_map(|block| block.views[at].as_ref());
            let _ = writeln!(out, "  {}: {}", rate.name(), sums(views));
        }
        let (dreams, days) = self.drops(&blocks);
        let _ = writeln!(
            out,
            "  a drop of {} points: after a dream {} of {}, after a day without a promotion {} of {}",
            super::numbers::DROP,
            dreams.n,
            dreams.of,
            days.n,
            days.of
        );
        out
    }

    /// The part of it that the user sees.
    #[must_use]
    pub fn table(&self) -> Table {
        let blocks = self.blocks();
        let mut full: Vec<&Block<'_>> = blocks.iter().filter(|block| block.is_full()).collect();
        // The sort keeps the projects of one dream in their order.
        full.sort_by_key(|block| std::cmp::Reverse(block.nth));
        let compared: BTreeSet<&str> = full.iter().map(|block| &*block.dream.run).collect();
        let (dreams, days) = self.drops(&blocks);
        let is_enough = dreams.of >= LEAST && days.of >= LEAST;
        Table {
            compared: compared.len(),
            cut: blocks.iter().filter(|block| block.is_cut()).count(),
            filling: blocks
                .iter()
                .filter(|b| !b.is_full() && !b.is_cut())
                .count(),
            drops: is_enough.then_some((dreams, days)),
            windows: full.into_iter().take(SHOWN).map(window).collect(),
        }
    }

    fn drops(&self, blocks: &[Block<'_>]) -> (Share, Share) {
        let full = blocks.iter().filter(|block| block.is_full());
        let dreams = Share::of(full.map(Block::fell));
        let days = self
            .tasks
            .keys()
            .flat_map(|project| self.quiet_days(project));
        (dreams, Share::of(days))
    }

    /// A project's rate over all its tasks (SH2).
    fn whole_rate(&self, project: &ProjectId, rate: Rate) -> String {
        if rate == Rate::PassedFirst && !self.has_tests(project) {
            return NO_TESTS.to_owned();
        }
        let tasks = self.tasks.get(project).into_iter().flatten();
        let share = Share::of(tasks.filter_map(|task| rate.of(task)));
        if share.of < FEW {
            return format!("too few to tell ({} tasks)", share.of);
        }
        share_text(share)
    }
}

fn share_text(share: Share) -> String {
    format!("{} of {} ({}%)", share.n, share.of, share.percent())
}

fn share_in(rate: Rate, tasks: &[&Task]) -> Share {
    Share {
        n: good(rate, tasks),
        of: tasks.len(),
    }
}

fn write_view(out: &mut String, rate: Rate, view: Option<&View<'_>>, dream: &Dream) {
    let name = rate.name();
    let _ = match view {
        None => writeln!(out, "  {name}: {NO_TESTS}"),
        Some(View::Cut { after, by }) => {
            writeln!(
                out,
                "  {name}: cut short at {after} of {AFTER} by {}",
                by.as_str()
            )
        }
        Some(View::Filling {
            before,
            after,
            waiting,
        }) => {
            let waits = match waiting {
                0 => String::new(),
                waiting => format!(", {waiting} without a final label"),
            };
            writeln!(
                out,
                "  {name}: not full: before {before} of {BEFORE}, after {after} of {AFTER}{waits}"
            )
        }
        Some(View::Full { before, after }) => {
            let (then, now) = (share_in(rate, before), share_in(rate, after));
            let fired = if is_drop(then.n, now.n) {
                ", would have fired"
            } else {
                ""
            };
            let (calls_then, calls_now) = (calls(before), calls(after));
            writeln!(
                out,
                "  {name}: before {}, after {}, drop {}{fired}\n    model calls: {} before ({} tasks), {} after ({} tasks)\n    its memories: {}",
                share_text(then),
                share_text(now),
                drop_text(then.n, now.n),
                calls_then.0,
                calls_then.1,
                calls_now.0,
                calls_now.1,
                had(rate, after, dream),
            )
        }
    };
}

/// The median of the tasks' calls, and of how many tasks (WO5).
fn calls(tasks: &[&Task]) -> (String, usize) {
    let calls = tasks.iter().filter_map(|task| task.had.as_ref()?.calls);
    let mut calls: Vec<u64> = calls.collect();
    calls.sort_unstable();
    let half = calls.len() / 2;
    let median = match calls[..] {
        [] => "unknown".to_owned(),
        _ if calls.len() % 2 == 1 => calls[half].to_string(),
        _ => {
            let both = calls[half - 1] + calls[half];
            let rest = if both % 2 == 1 { ".5" } else { "" };
            format!("{}{rest}", both / 2)
        }
    };
    (median, calls.len())
}

/// How often what the dream promoted was in front of the tasks that went wrong, and of the others (WO6).
fn had(rate: Rate, after: &[&Task], dream: &Dream) -> String {
    let promoted: BTreeSet<&NodeId> = dream.promoted.values().flatten().collect();
    let had = |task: &&&Task| {
        let own = task.had.as_ref();
        own.is_some_and(|own| own.memories.iter().any(|id| promoted.contains(id)))
    };
    let (well, badly): (Vec<&&Task>, Vec<&&Task>) =
        after.iter().partition(|task| rate.of(task) == Some(true));
    let count = |tasks: &[&&Task]| tasks.iter().filter(|task| had(task)).count();
    format!(
        "in {} of {} tasks that went wrong, in {} of {} others",
        count(&badly),
        badly.len(),
        count(&well),
        well.len()
    )
}

fn sums<'a>(views: impl Iterator<Item = &'a View<'a>>) -> String {
    let (mut full, mut filling) = (0, 0);
    let mut cuts: BTreeMap<Cut, usize> = BTreeMap::new();
    for view in views {
        match view {
            View::Full { .. } => full += 1,
            View::Filling { .. } => filling += 1,
            View::Cut { by, .. } => *cuts.entry(*by).or_default() += 1,
        }
    }
    let why = Cut::ALL.into_iter().filter_map(|cut| {
        let count = cuts.get(&cut)?;
        Some(format!("{} {count}", cut.as_str()))
    });
    let why: Vec<String> = why.collect();
    let why = if why.is_empty() {
        String::new()
    } else {
        format!(" ({})", why.join(", "))
    };
    let cut: usize = cuts.values().sum();
    format!("{full} full, {cut} cut short{why}, {filling} not full")
}

fn window(block: &Block<'_>) -> Window {
    let [passed_first, not_corrected] = [0, 1].map(|at| match &block.views[at] {
        None => Compared::NoTests,
        Some(View::Full { before, after }) => Compared::Rates {
            before: share_in(Rate::BOTH[at], before),
            after: share_in(Rate::BOTH[at], after),
        },
        Some(View::Cut { .. } | View::Filling { .. }) => Compared::TooFew,
    });
    Window {
        run: block.dream.run.clone(),
        at: block.dream.at.clone(),
        project: block.project.clone(),
        passed_first,
        not_corrected,
    }
}
