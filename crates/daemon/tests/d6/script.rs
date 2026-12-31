//! STEPS: a dream whose steps make the standard calls, and that a test can hold at any step.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

use svapna_dream::{
    Ask, Asked, Caller, Committed, DreamError, EndReason, Night, NightEnd, Over, Phase, Role, Run,
    StepResult, Steps, Stop, Trace,
};
use svapna_memory::{CommitId, MemoryRepo};
use svapna_provider::clock::BoxFuture;
use svapna_provider::{Message, Part};

use crate::fc::Fc;
use crate::lab::{CH1, MARK, answer, chat, night, note};
use crate::tf::standard;
use crate::w::HANG;

/// What the last step does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// It finds nothing.
    Empty,
    /// It commits a note.
    Note,
    /// It commits NIGHT on SEED, memory included.
    Night,
    /// The disk is full.
    Fails,
}

struct State {
    read: Vec<&'static str>,
    group: Vec<&'static str>,
    debates: Vec<[&'static str; 3]>,
    end: End,
    log: Vec<String>,
    held: Vec<&'static str>,
    waiting: Option<&'static str>,
    /// What the next build commits in place of its end.
    own: Option<Night>,
}

/// The script; clones share it, and a new run starts it anew.
#[derive(Clone)]
pub struct Script {
    fc: Fc,
    state: Arc<(Mutex<State>, Condvar)>,
    /// Weak, since memory that is held keeps git in a home that is to be deleted.
    pub memory: Arc<OnceLock<Weak<MemoryRepo>>>,
    /// The home of the copy that a trial's nights work on.
    pub copy: Arc<OnceLock<PathBuf>>,
}

impl Script {
    /// SHORT, which commits a note.
    pub fn short(fc: &Fc) -> Self {
        let state = State {
            read: vec!["r1"],
            group: vec!["g1"],
            debates: vec![["a1", "s1", "v1"]],
            end: End::Note,
            log: Vec::new(),
            held: Vec::new(),
            waiting: None,
            own: None,
        };
        Self {
            fc: fc.clone(),
            state: Arc::new((Mutex::new(state), Condvar::new())),
            memory: Arc::default(),
            copy: Arc::default(),
        }
    }

    /// The same script for a daemon on another memory.
    pub fn elsewhere(&self) -> Self {
        Self {
            memory: Arc::default(),
            copy: Arc::default(),
            ..self.clone()
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn calls(
        &self,
        read: &[&'static str],
        group: &[&'static str],
        debates: &[[&'static str; 3]],
    ) {
        let mut state = self.state();
        state.read = read.to_vec();
        state.group = group.to_vec();
        state.debates = debates.to_vec();
    }

    /// A dream that asks nothing and finds nothing.
    pub fn nothing(&self) {
        self.calls(&[], &[], &[]);
        self.ends(End::Empty);
    }

    pub fn ends(&self, end: End) {
        self.state().end = end;
    }

    /// The next build commits this, with a note.
    pub fn commits(&self, own: Night) {
        self.state().own = Some(own);
    }

    /// The commit that the nights' memory is at.
    fn base(&self) -> CommitId {
        if let Some(copy) = self.copy.get() {
            let live = copy.join("memory.git").join("refs/heads/live");
            let live = std::fs::read_to_string(live).expect("the copy's memory");
            return CommitId::parse(live.trim()).expect("a commit");
        }
        let memory = self.memory.get().and_then(Weak::upgrade);
        let memory = memory.expect("the daemon's memory");
        memory.status().last.expect("a trusted commit")
    }

    /// Each step's begin so far, such as `read 22 23:00:00`, and `built` once a build is through.
    pub fn log(&self) -> Vec<String> {
        self.state().log.clone()
    }

    /// How often the last step was through.
    pub fn built(&self) -> usize {
        self.count("built")
    }

    pub fn count(&self, step: &str) -> usize {
        let log = self.log();
        log.iter().filter(|line| line.starts_with(step)).count()
    }

    /// Later steps of this name keep the dream's thread until they are released.
    pub fn hold(&self, step: &'static str) {
        self.state().held.push(step);
    }

    pub fn release(&self) {
        self.state().held.clear();
        self.state.1.notify_all();
    }

    pub fn is_held(&self) -> bool {
        self.state().waiting.is_some()
    }

    fn pass(&self, step: &'static str) {
        let line = format!("{step} {}", self.fc.label());
        let mut state = self.state();
        state.log.push(line);
        let until = Instant::now() + HANG;
        while state.held.contains(&step) && Instant::now() < until {
            state.waiting = Some(step);
            let wait = self.state.1.wait_timeout(state, Duration::from_millis(50));
            state = wait.unwrap_or_else(PoisonError::into_inner).0;
        }
        state.waiting = None;
    }

    pub fn steps(&self) -> Box<dyn Steps> {
        Box::new(Scripted(self.clone()))
    }
}

struct Scripted(Script);

async fn ask(caller: &mut Caller<'_>, key: &str, role: Role, phase: Phase) -> StepResult {
    let (input, _, limit) = standard(key);
    let text = format!("{MARK} tokens={input} key={key} end");
    let messages = [Message {
        role: svapna_provider::Role::User,
        parts: vec![Part::Text {
            text,
            provider: None,
        }],
    }];
    let chats = [chat(CH1)];
    let ask = Ask {
        role,
        phase,
        trace: match phase {
            Phase::Read => Trace::Observations,
            Phase::Debate => Trace::Debates,
        },
        key,
        chats: &chats,
        system: "DREAM-TEXT system",
        messages: &messages,
        thinking: Some("medium"),
        output_limit: u32::try_from(limit).expect("small"),
        schema: None,
    };
    let keep = |reply: &svapna_dream::Reply| Some(answer(&reply.text));
    Ok(match caller.ask(&ask, &keep).await? {
        Asked::Stop(stop) => Some(stop),
        Asked::Good(_) | Asked::Bad | Asked::Declined | Asked::Failed => None,
    })
}

async fn all(caller: &mut Caller<'_>, keys: Vec<&'static str>) -> StepResult {
    for key in keys {
        if let Some(stop) = ask(caller, key, Role::Dream, Phase::Read).await? {
            return Ok(Some(stop));
        }
    }
    Ok(None)
}

impl Steps for Scripted {
    fn late_facts<'a>(&'a mut self, _: &'a Run) -> BoxFuture<'a, StepResult> {
        self.0.pass("lateFacts");
        Box::pin(async { Ok(None) })
    }

    fn read<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        self.0.pass("read");
        let keys = self.0.state().read.clone();
        Box::pin(all(caller, keys))
    }

    fn labels<'a>(&'a mut self, _: &'a Run) -> BoxFuture<'a, StepResult> {
        self.0.pass("labels");
        Box::pin(async { Ok(None) })
    }

    fn group<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        self.0.pass("group");
        let keys = self.0.state().group.clone();
        Box::pin(all(caller, keys))
    }

    fn debate<'a>(&'a mut self, caller: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        self.0.pass("debate");
        let debates = self.0.state().debates.clone();
        Box::pin(async move {
            for [advocate, skeptic, verdict] in debates {
                let reserved = [advocate, skeptic, verdict].map(|key| {
                    let (input, _, limit) = standard(key);
                    input + limit
                });
                if !caller.fits(Phase::Debate, &reserved)? {
                    if caller.over() != Some(Over::Stopped) {
                        caller.end_night()?;
                    }
                    return Ok(None::<Stop>);
                }
                let roles = [Role::Dream, Role::Skeptic, Role::Dream];
                for (key, role) in [advocate, skeptic, verdict].into_iter().zip(roles) {
                    if let Some(stop) = ask(caller, key, role, Phase::Debate).await? {
                        return Ok(Some(stop));
                    }
                }
            }
            Ok(None)
        })
    }

    fn promotions<'a>(&'a mut self, _: &'a mut Caller<'_>) -> BoxFuture<'a, StepResult> {
        self.0.pass("promotions");
        Box::pin(async { Ok(None) })
    }

    fn build(&mut self, run: &Run) -> Result<NightEnd, DreamError> {
        self.0.pass("build");
        let (end, own) = {
            let mut state = self.0.state();
            (state.end, state.own.take())
        };
        let wanted = match end {
            _ if own.is_some() => Night {
                note: Some(note()),
                ..own.unwrap_or_default()
            },
            End::Empty => {
                run.drop_run(EndReason::Empty)?;
                self.0.pass("built");
                return Ok(NightEnd::Empty);
            }
            End::Fails => {
                let path = "a full disk".into();
                return Err(DreamError::Io { path });
            }
            End::Note => Night {
                note: Some(note()),
                ..Night::default()
            },
            End::Night => night(true),
        };
        let base = self.0.base();
        let done = run.commit(base, |_| Ok(wanted))?;
        self.0.pass("built");
        Ok(match done {
            Committed::Applied => NightEnd::Applied,
            Committed::Empty => NightEnd::Empty,
        })
    }
}
