//! `dream.memory` and `dream.marks`: how a memory does, and why (V2.5 D10a SM1).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{Kind, NodeId, Scope};
use svapna_protocol::{
    DreamBench, DreamConfidence, DreamMark, DreamMarksParams, DreamMarksResult, DreamMemoryParams,
    DreamMemoryResult, DreamMoment, DreamMomentWhy, DreamNamed,
};
use svapna_store::parse_rfc3339;

use super::learnings::is_the_users;
use super::{MOST, Refused, View, id_of, number, project_of, scope_word};
use crate::DreamError;
use crate::change::{BenchState, Event, MAX_SCORE};
use crate::ledger::Ledger;
use crate::scores::{LINE, Level, Moment, Moved, Rests, confidence};

/// From how many tasks on a memory counts as not working (D7 RP1).
const TASKS: usize = 2;

impl View<'_> {
    /// `dream.memory`.
    /// # Errors
    /// [`Refused`]: `UnknownMemory` and `DeletedMemory` go by memory, not by what dreams know.
    pub fn memory(&self, params: &DreamMemoryParams) -> Result<DreamMemoryResult, Refused> {
        let id = id_of(&params.id)?;
        let files = self.shelf().ok_or(Refused::NoMemory)?;
        let Some((scope, _, node)) = files.find(&id) else {
            return Err(match files.buried(&id) {
                Some(_) => Refused::DeletedMemory,
                None => Refused::UnknownMemory,
            });
        };
        let known = self.known(&id).filter(|_| node.kind != Kind::Index);
        let value = known.and_then(|known| known.score);
        let level = known.zip(self.today()).map(|(known, today)| {
            let rests = Rests {
                sources: &known.sources,
                against: known.against.as_ref(),
                stated: node.stated,
                by_user: is_the_users(node),
            };
            confidence(rests, &self.worked(scope), &today)
        });
        let mut history = points(&self.dreams.score_history(&id)?);
        history.reverse();
        let left = number(history.len().saturating_sub(MOST));
        history.truncate(MOST);
        let last_used = self.look_back(&id, &mut history)?;
        Ok(DreamMemoryResult {
            score: value.map(|value| shown(i64::from(value))),
            confidence: level.map(|level| match level {
                Level::Low => DreamConfidence::Low,
                Level::Medium => DreamConfidence::Medium,
                Level::High => DreamConfidence::High,
            }),
            state: match self.bench_state(&id) {
                BenchState::None => None,
                BenchState::Probation => Some(DreamBench::Probation),
                BenchState::Deletion => Some(DreamBench::Deletion),
                BenchState::Stale => Some(DreamBench::Stale),
                BenchState::Regression => Some(DreamBench::Regression),
            },
            last_used,
            id: id.to_string(),
            history,
            left,
        })
    }

    /// The day of the newest task that said it used the memory (Q33); gives each moment the chat of its task.
    fn look_back(
        &self,
        id: &NodeId,
        history: &mut [DreamMoment],
    ) -> Result<Option<String>, DreamError> {
        let mut newest: Option<(String, String)> = None;
        let tasks = history.iter().filter_map(|moment| moment.task.clone());
        let tasks: BTreeSet<String> = tasks.collect();
        let mut chats: BTreeMap<String, String> = BTreeMap::new();
        self.dreams.look(|now| {
            Ledger::each(now.folders, |_, _, event| match event {
                Event::TaskMemory {
                    task,
                    started,
                    declared,
                    ..
                } if declared.contains(id) => {
                    let one = (started, task);
                    newest = newest.take().max(Some(one));
                }
                Event::Label { task, chat, .. } if tasks.contains(&task) => {
                    chats.insert(task, chat.to_string());
                }
                _ => {}
            })
        })??;
        for moment in history {
            let task = moment.task.as_ref();
            moment.chat = task.and_then(|task| chats.get(task).cloned());
        }
        Ok(newest.and_then(|(started, task)| {
            if let Some(label) = self.ledger().labels.get(&task) {
                return Some(label.ended.as_str().to_owned());
            }
            let started = parse_rfc3339(&started)?;
            Some(self.dreams.shared.clock.local_day(started))
        }))
    }

    /// `dream.marks`.
    /// # Errors
    /// [`Refused`].
    pub fn marks(&self, params: &DreamMarksParams) -> Result<DreamMarksResult, Refused> {
        let project = project_of(params.project_id.as_deref())?.map(Scope::Project);
        let is_asked = |scope: &Scope| project.as_ref().is_none_or(|own| own == scope);
        let mut found = DreamMarksResult {
            stale: Vec::new(),
            fading: Vec::new(),
            not_working: Vec::new(),
            left: 0,
        };
        let Some(files) = self.shelf() else {
            return Ok(found);
        };
        for (scope, node) in files.benched().filter(|(scope, _)| is_asked(scope)) {
            if self.bench_state(&node.id) == BenchState::Stale {
                found.stale.push(DreamNamed {
                    id: node.id.to_string(),
                    scope: scope_word(scope),
                    title: self.text(&node.title),
                });
            }
        }
        for (scope, node) in files.all_live().filter(|(scope, _)| is_asked(scope)) {
            let known = self.known(&node.id).filter(|_| node.kind != Kind::Index);
            let Some(known) = known.filter(|_| !node.id.is_root()) else {
                continue;
            };
            let mark = || DreamMark {
                id: node.id.to_string(),
                scope: scope_word(scope),
            };
            if !node.pinned && known.score.is_some_and(|score| score < LINE) {
                found.fading.push(mark());
            }
            if known.not_working.len() >= TASKS && !self.cleared.contains(&node.id) {
                found.not_working.push(mark());
            }
        }
        let mut room = MOST;
        let mut left = 0;
        cut(&mut found.stale, &mut room, &mut left);
        cut(&mut found.fading, &mut room, &mut left);
        cut(&mut found.not_working, &mut room, &mut left);
        found.left = number(left);
        Ok(found)
    }
}

/// Keeps what still has room, and counts the rest.
fn cut<T>(list: &mut Vec<T>, room: &mut usize, left: &mut usize) {
    *left += list.len().saturating_sub(*room);
    list.truncate(*room);
    *room -= list.len();
}

/// Points out of thousandths.
fn shown(thousandths: i64) -> f64 {
    let whole = i32::try_from(thousandths).unwrap_or(i32::MAX);
    f64::from(whole) / 1000.0
}

/// The moments with what each really changed, oldest first; a blame that cost nothing yet is one of 0 points.
fn points(moments: &[Moment]) -> Vec<DreamMoment> {
    let blamed = moments.iter().filter(|one| one.what == "blame");
    let blamed: BTreeSet<_> = blamed.filter_map(|one| one.who.as_ref()).collect();
    let mut score = 0;
    let mut all = Vec::new();
    for one in moments {
        let is_strike = one.what == "strike";
        if is_strike && one.who.as_ref().is_some_and(|task| blamed.contains(task)) {
            continue;
        }
        let (why, points) = match one.by {
            Moved::To(value) => {
                score = i64::from(value);
                (DreamMomentWhy::Set, score)
            }
            Moved::By(delta) => {
                let next = (score + delta).clamp(0, i64::from(MAX_SCORE));
                let change = next - score;
                score = next;
                let why = match one.what.as_str() {
                    "reward" => DreamMomentWhy::Reward,
                    "contradicted" => DreamMomentWhy::Contradicted,
                    "decay" => DreamMomentWhy::Decay,
                    _ => DreamMomentWhy::Blame,
                };
                (why, change)
            }
        };
        let is_task = |who: &&String| match why {
            DreamMomentWhy::Reward | DreamMomentWhy::Blame => true,
            // Words outside a task are named by their chat and message, or by their item.
            DreamMomentWhy::Contradicted => !who.contains(':') && NodeId::parse(who).is_none(),
            DreamMomentWhy::Set | DreamMomentWhy::Decay => false,
        };
        all.push(DreamMoment {
            why,
            points: shown(points),
            task: one.who.as_ref().filter(is_task).cloned(),
            chat: None,
            day: one.day.as_str().to_owned(),
        });
    }
    all
}
