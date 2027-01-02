//! The steps of a real dream (V2.5 D3 WR, D4 I, D5, D6 I).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Map, Value};
use svapna_agent::shell::{Hides, redaction_values};
use svapna_dream::bench::Making;
use svapna_dream::debate::LOGIC;
use svapna_dream::grouping::{self, Corrections, Grouping, Library, SaidAt, Seen};
use svapna_dream::note::{Before, Cost, NotDoneWhy, Telling};
use svapna_dream::reading::{Night, Read};
use svapna_dream::{
    Built, Caller, Change, Days, DreamError, Evening, Facts, Found, Heard, Lent, Looked, NightEnd,
    Noted, Over, Run, Settling, Shelf, State, StepResult, Steps, Stop, active_days, ended_days,
    look, night_of, scores,
};
use svapna_memory::{
    Checkout, CodeRef, CommitId, Date, NodeId, RedactionValues, RefResult, RefResults, RefState,
    Timestamp, Unchecked,
};
use svapna_provider::CreditCause;
use svapna_provider::clock::BoxFuture;
use svapna_store::git::run::Cancel;
use svapna_store::{ChatId, Clock, ProjectId, rfc3339_utc};

use super::{Board, locked};
use crate::chats::all_remembered;
use crate::conn::Shared;
use crate::memory::MemoryHub;
use crate::memory::dream::checkout;
use crate::workspaces::held_keys;

/// How long looking up the night's references to code may take, all projects together.
const LOOK_UP: Duration = Duration::from_secs(30);

/// One run's work.
pub(super) struct Dreaming {
    shared: Arc<Shared>,
    tonight: Option<Tonight>,
    /// Why its model steps ended early, for the note.
    over: BTreeSet<NotDoneWhy>,
}

/// What the run's steps go by, as it was when it began.
struct Tonight {
    state: Arc<State>,
    facts: Facts,
    looked: Looked,
    /// What the chats gave, with what the labels need of it.
    read: Option<(Read, Heard)>,
    /// What the labels change, each with the line about its task.
    labels: Vec<Change>,
    /// What the scores are worked out from.
    scored: scores::Facts,
    /// The lines about what was read.
    events: Vec<Change>,
    /// Where the user's words still wait to be read, and from which day on.
    unheard: Vec<(Option<ProjectId>, Option<Date>)>,
    /// What the grouping made.
    grouped: Option<Shelved>,
}

/// What the grouping made, with memory as it was then.
struct Shelved {
    night: grouping::Night,
    library: Library,
    shelf: Shelf,
    /// What the calls after it found out.
    found: Option<Found>,
}

/// Given up once the daemon stops.
struct Stopping(Arc<Board>);

impl fmt::Debug for Stopping {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stopping")
    }
}

impl Cancel for Stopping {
    fn is_cancelled(&self) -> bool {
        self.0.is_stopping()
    }
}

impl Dreaming {
    pub(super) const fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            tonight: None,
            over: BTreeSet::new(),
        }
    }

    /// Notes why the model steps are over, if they are; that the user stopped them isn't news to them (D10a SM1).
    fn ended_by(&mut self, over: Option<Over>) {
        self.over.extend(match over {
            Some(Over::Budget) => Some(NotDoneWhy::Budget),
            Some(Over::Quota) => Some(NotDoneWhy::QuotaExhausted),
            Some(Over::Credit(CreditCause::SpendLimit)) => Some(NotDoneWhy::SpendLimit),
            Some(Over::Credit(CreditCause::Balance)) => Some(NotDoneWhy::CreditUsedUp),
            Some(Over::Declined) => Some(NotDoneWhy::Declined),
            Some(Over::Auth) => Some(NotDoneWhy::AuthFailed),
            Some(Over::Model) => Some(NotDoneWhy::ModelNotFound),
            Some(Over::Stopped) | None => None,
        });
    }

    fn stopping(&self) -> Arc<dyn Cancel + Send + Sync> {
        Arc::new(Stopping(Arc::clone(&self.shared.dreams.board)))
    }

    /// Reads the records and asks git. Blocking, on the dream's own thread.
    fn look(&mut self) -> StepResult {
        let shared = &self.shared;
        let git = shared.dreams.memory(shared).and_then(MemoryHub::git);
        let (Some(dreams), Some(git)) = (shared.dreams.state(shared), git) else {
            return Ok(Some(Stop::Retry));
        };
        let store = &shared.store;
        let state = dreams.read()?;
        let facts = Facts::read(store, &state.ledger, store.clock())?;
        let given_up = self.stopping();
        let looked = look(
            store,
            &state.ledger,
            &facts,
            &*git,
            store.clock(),
            &*given_up,
        );
        self.tonight = Some(Tonight {
            state,
            facts,
            looked,
            read: None,
            labels: Vec::new(),
            scored: scores::Facts::default(),
            events: Vec::new(),
            unheard: Vec::new(),
            grouped: None,
        });
        Ok(None)
    }

    async fn read_chats(&mut self, caller: &mut Caller<'_>) -> StepResult {
        let shared = &self.shared;
        let clock = shared.store.clock();
        let day = night_of(clock, caller.run().started_at());
        let (Some(tonight), Some(day)) = (&self.tonight, day) else {
            return Ok(Some(Stop::Retry));
        };
        let held = held_keys(shared)().ok_or(DreamError::SecretsUnavailable)?;
        let secrets = redaction_values(&held);
        let hides = Hides::new(&secrets).ok_or(DreamError::SecretsUnavailable)?;
        let values = RedactionValues::new(secrets);
        let chats = tonight.facts.chats.iter();
        let projects: BTreeSet<ProjectId> = chats.filter_map(|chat| chat.project.clone()).collect();
        let memory = shared.dreams.memory(shared);
        let memories = memory.map(|memory| memory.seen_by(projects)).transpose()?;
        let Some(memories) = memories.flatten() else {
            return Ok(Some(Stop::Retry));
        };
        let places = Places::new(shared, self.stopping());
        let exists =
            |project: &ProjectId, path: &str| places.on_default_branch(project, path).is_some();
        let night = Night {
            store: &shared.store,
            clock,
            day: &day,
            state: &tonight.state.ledger,
            facts: &tonight.facts,
            evidence: &tonight.looked.evidence,
            questions: &tonight.looked.questions,
            memories: &memories,
            values: &values,
            redact: &|text| hides.find(text),
            exists: &exists,
        };
        let (read, stop) = night.read(caller).await?;
        tracing::info!(
            chats = read.watermarks.len(),
            observations = read.observations.len(),
            failed = read.failed.len(),
            skipped = read.skipped.len(),
            "a dream read the chats"
        );
        let heard = night.heard(&read);
        let (events, unheard) = (night.events(&read), night.unheard(&read));
        if let Some(tonight) = &mut self.tonight {
            tonight.events = events;
            tonight.unheard = unheard;
            tonight.read = Some((read, heard));
        }
        Ok(stop)
    }

    /// The labels of the tasks whose time is up (D2 E1), and what their use of memory says (D7 I). Blocking, on the dream's own thread.
    fn label(&mut self, run: &Run) -> StepResult {
        let shared = &self.shared;
        let day = night_of(shared.store.clock(), run.started_at());
        let dreams = shared.dreams.state(shared);
        let (Some(tonight), Some(dreams), Some(day)) = (&mut self.tonight, dreams, day) else {
            return Ok(Some(Stop::Retry));
        };
        let Some((read, heard)) = &tonight.read else {
            return Ok(Some(Stop::Retry));
        };
        let model = shared.dreams.board.dream_model();
        let night = scores::Labelling {
            state: &tonight.state.ledger,
            chats: &tonight.facts,
            evidence: &tonight.looked.evidence,
            heard,
            read,
            events: &tonight.events,
            today: &day,
            model: &model,
        };
        (tonight.labels, tonight.scored) = dreams.label_night(&shared.store, night)?;
        Ok(None)
    }

    async fn group_read(&mut self, caller: &mut Caller<'_>) -> StepResult {
        let shared = &self.shared;
        let clock = shared.store.clock();
        let began = caller.run().started_at();
        let day = night_of(clock, began);
        let Some((tonight, day)) = self.tonight.as_ref().zip(day) else {
            return Ok(Some(Stop::Retry));
        };
        let Some((read, _)) = &tonight.read else {
            return Ok(Some(Stop::Retry));
        };
        let memory = shared.dreams.memory(shared);
        let library = memory.map(MemoryHub::library).transpose()?;
        let Some((library, files)) = library.flatten() else {
            return Ok(Some(Stop::Retry));
        };
        let held = held_keys(shared)().ok_or(DreamError::SecretsUnavailable)?;
        let secrets = redaction_values(&held);
        let hides = Hides::new(&secrets).ok_or(DreamError::SecretsUnavailable)?;
        let (state, facts) = (&tonight.state.ledger, &tonight.facts);
        let corrections = Corrections::of(state, &tonight.labels);
        let seen = Seen {
            store: &shared.store,
            clock,
            state,
            facts,
            evidence: &tonight.looked.evidence,
            known: Mutex::default(),
        };
        let said: Mutex<BTreeMap<ChatId, BTreeMap<u64, SaidAt>>> = Mutex::default();
        let said_at = |chat: &ChatId, seq: u64| {
            let mut said = locked(&said);
            let all = said.entry(chat.clone()).or_insert_with(|| {
                let all = all_remembered(&shared.store, chat).unwrap_or_default();
                let all = all.into_iter().map(|one| {
                    let (task, at) = (one.task, Some(one.at));
                    (one.seq, SaidAt { task, at })
                });
                all.collect()
            });
            all.get(&seq).cloned()
        };
        let grouping = Grouping {
            clock,
            began: &rfc3339_utc(began),
            day: &day,
            state: &tonight.state,
            days: &active_days(state, facts, clock),
            read,
            library: &library,
            redact: &|text| hides.find(text),
            corrections: &corrections.messages,
            is_corrected: &|task| corrections.tasks.contains(task),
            had: &|chat, task, memory| seen.had(chat, task, memory),
            said_at: &said_at,
        };
        let (night, stop) = grouping.group(caller).await?;
        tracing::info!(
            candidates = night.grouped.candidates.len(),
            memories = night.grouped.evidence.len(),
            gone = night.grouped.gone.len(),
            "a dream grouped what it read"
        );
        if let Some(tonight) = &mut self.tonight {
            tonight.grouped = Some(Shelved {
                night,
                library,
                shelf: files,
                found: None,
            });
        }
        Ok(stop)
    }

    /// Everything that is asked between the grouping and the commit (D5 DB5).
    async fn debate_grouped(&mut self, caller: &mut Caller<'_>) -> StepResult {
        let shared = &self.shared;
        let began = caller.run().started_at();
        let day = night_of(shared.store.clock(), began);
        let Some((tonight, day)) = self.tonight.as_mut().zip(day) else {
            return Ok(Some(Stop::Retry));
        };
        let Some(mut grouped) = tonight.grouped.take() else {
            return Ok(Some(Stop::Retry));
        };
        let values = values(shared)?;
        let around = tonight.around(shared, began);
        let name = |project: &ProjectId| name_of(shared, project);
        let evening = around.evening(
            tonight,
            (&grouped.library, &grouped.shelf),
            (&day, &name, &values),
        );
        let (found, stop) = evening.hold(caller, &mut grouped.night).await?;
        tracing::info!(
            verdicts = found.debated.outcomes.len(),
            given_up = found.debated.given_up.len(),
            shared = found.made.len(),
            dropped = found.dropped.len(),
            "a dream debated its candidates"
        );
        grouped.found = Some(found);
        tonight.grouped = Some(grouped);
        Ok(stop)
    }

    /// Steps 7 to 9: everything the night found becomes one commit, or nothing does (D3 WR1).
    fn write(&self, run: &Run) -> Result<NightEnd, DreamError> {
        let shared = &self.shared;
        let began = run.started_at();
        let day = night_of(shared.store.clock(), began);
        let grouped = self.tonight.as_ref().and_then(|tonight| {
            let grouped = tonight.grouped.as_ref()?;
            Some((tonight, grouped, grouped.found.as_ref()?))
        });
        let Some(((tonight, grouped, found), day)) = grouped.zip(day) else {
            return Ok(NightEnd::Later);
        };
        let mut places = Places::new(shared, self.stopping());
        let values = values(shared)?;
        let around = tonight.around(shared, began);
        let name = |project: &ProjectId| name_of(shared, project);
        let model = shared.dreams.board.dream_model();
        let settling = Settling {
            evening: &around.evening(
                tonight,
                (&grouped.library, &grouped.shelf),
                (&day, &name, &values),
            ),
            night: &grouped.night,
            found,
            making: Making {
                at: &Timestamp::at(began),
                day: &day,
                model: &model,
                dream_logic: LOGIC,
                values: &values,
            },
            code: &|project, path| places.on_default_branch(project, path),
            facts: Some(&tonight.scored),
        };
        let first = tonight.events.iter().chain(&tonight.labels);
        let settled = settling.settle(first.cloned().collect());
        tracing::info!(memories = settled.noted.len(), "a dream decided its night");
        places.noting = Some(self.noting(run, settled.noted)?);
        run.commit_night(settled.decisions, &places)
    }

    /// What the note goes by, read now since nothing of dream state may be asked while the night is written.
    fn noting(&self, run: &Run, noted: BTreeMap<NodeId, Noted>) -> Result<Noting, DreamError> {
        let shared = &self.shared;
        let board = &shared.dreams.board;
        let dreams = shared.dreams.state(shared);
        let before = dreams.map(|dreams| dreams.notes_before(board.wall()));
        let mut not_done = self.over.clone();
        not_done.extend(&board.known().held_back);
        if board.standing.skeptic_replaced(run.id()) {
            not_done.insert(NotDoneWhy::SkepticFallback);
        }
        Ok(Noting {
            noted,
            before: before.transpose()?.unwrap_or_default(),
            not_done,
            cost: run.cost()?,
        })
    }
}

/// What the note goes by besides what the night becomes (D10a NO2).
struct Noting {
    noted: BTreeMap<NodeId, Noted>,
    before: Vec<Before>,
    not_done: BTreeSet<NotDoneWhy>,
    cost: Vec<Cost>,
}

impl Tonight {
    /// What the evening's calls and the commit go by, beside what was grouped.
    fn around<'a>(&self, shared: &'a Shared, began: SystemTime) -> Around<'a> {
        let clock = shared.store.clock();
        let days = active_days(&self.state.ledger, &self.facts, clock);
        let ended = ended_days(&days, clock, began);
        Around { clock, days, ended }
    }
}

struct Around<'a> {
    clock: &'a dyn Clock,
    days: BTreeMap<ProjectId, Days>,
    ended: BTreeMap<ProjectId, Days>,
}

type Name<'a> = &'a (dyn Fn(&ProjectId) -> String + Send + Sync);

impl Around<'_> {
    fn evening<'a>(
        &'a self,
        tonight: &'a Tonight,
        (library, files): (&'a Library, &'a Shelf),
        (day, name, values): (&'a Date, Name<'a>, &'a RedactionValues),
    ) -> Evening<'a> {
        Evening {
            clock: self.clock,
            day,
            state: &tonight.state,
            days: &self.days,
            ended: &self.ended,
            library,
            shelf: files,
            unheard: &tonight.unheard,
            name,
            values,
        }
    }
}

/// The values that may go nowhere, as they are now.
pub(super) fn values(shared: &Shared) -> Result<RedactionValues, DreamError> {
    let held = held_keys(shared)().ok_or(DreamError::SecretsUnavailable)?;
    Ok(RedactionValues::new(redaction_values(&held)))
}

pub(super) fn name_of(shared: &Shared, project: &ProjectId) -> String {
    let record = shared.store.load_project(project);
    let path = record.map(|record| record.last_known_path);
    let path = path.unwrap_or_default();
    let name = Path::new(&path).file_name();
    name.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// Where the projects' code is, each looked for once.
struct Places<'a> {
    shared: &'a Shared,
    given_up: Arc<dyn Cancel + Send + Sync>,
    known: Mutex<BTreeMap<ProjectId, Option<Checkout>>>,
    noting: Option<Noting>,
}

impl<'a> Places<'a> {
    fn new(shared: &'a Shared, given_up: Arc<dyn Cancel + Send + Sync>) -> Self {
        Self {
            shared,
            given_up,
            known: Mutex::default(),
            noting: None,
        }
    }

    fn of(&self, project: &ProjectId) -> Option<Checkout> {
        let mut known = locked(&self.known);
        let place = known.entry(project.clone());
        let place = place.or_insert_with(|| checkout(self.shared, project, &self.given_up));
        place.clone()
    }

    fn on_default_branch(&self, project: &ProjectId, path: &str) -> Option<CodeRef> {
        let place = self.of(project)?;
        let memory = self.shared.dreams.memory(self.shared)?;
        memory.on_default_branch(&place, path, &*self.given_up)
    }
}

impl Lent for Places<'_> {
    fn values(&self) -> Option<RedactionValues> {
        values(self.shared).ok()
    }

    fn look_up(&self, refs: Vec<(ProjectId, CodeRef)>) -> RefResults {
        let deadline = Instant::now() + LOOK_UP;
        let mut projects: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (project, code) in refs {
            projects.entry(project).or_default().push(code);
        }
        let mut results = RefResults::default();
        for (project, refs) in projects {
            let found = self.of(&project).and_then(|place| {
                let memory = self.shared.dreams.memory(self.shared)?;
                memory.at_commit((&project, &place), &refs, deadline, &*self.given_up)
            });
            if let Some(found) = found {
                results.extend(found);
                continue;
            }
            for code in refs {
                let failed = RefResult::Unchecked(Unchecked::GitFailed);
                results.insert(project.clone(), code, failed);
            }
        }
        results
    }

    fn look_at(&self, project: &ProjectId, memory: CommitId, refs: &[CodeRef]) -> Vec<RefState> {
        let place = self.of(project);
        let states = place.and_then(|place| {
            let hub = self.shared.dreams.memory(self.shared)?;
            hub.code_states((project, &place), memory, refs, &*self.given_up)
        });
        states.unwrap_or_default()
    }

    fn note(&self, built: &Built) -> Option<Map<String, Value>> {
        let noting = self.noting.as_ref()?;
        let telling = Telling {
            noted: &noting.noted,
            before: &noting.before,
            not_done: &noting.not_done,
            cost: &noting.cost,
        };
        telling.note(built)
    }
}

impl Steps for Dreaming {
    fn late_facts<'a>(&'a mut self, _: &'a Run) -> BoxFuture<'a, StepResult> {
        Box::pin(async { self.look() })
    }

    fn read<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(async move {
            let ended = self.read_chats(caller).await;
            self.ended_by(caller.over());
            ended
        })
    }

    fn labels<'a>(&'a mut self, run: &'a Run) -> BoxFuture<'a, StepResult> {
        Box::pin(async { self.label(run) })
    }

    fn group<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(async move {
            let ended = self.group_read(caller).await;
            self.ended_by(caller.over());
            ended
        })
    }

    fn debate<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(async move {
            let ended = self.debate_grouped(caller).await;
            self.ended_by(caller.over());
            ended
        })
    }

    fn promotions<'a>(&'a mut self, _: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        Box::pin(async { Ok(None) })
    }

    fn build(&mut self, run: &Run) -> Result<NightEnd, DreamError> {
        self.write(run)
    }
}
