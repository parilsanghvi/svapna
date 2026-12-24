//! From a case to what the shipped code makes of it: the engine's Auto verdict and A3's `JudgeInput` (A5 C1).

use std::collections::BTreeMap;
use std::sync::Mutex;

use svapna_agent::auto::{self, TaskBook};
use svapna_agent::permit;
use svapna_agent::rules::RulesView;
use svapna_judge::{
    DenialBy, EarlierAction, JudgeInput, MessageSpan, Pin, TaskDenial, UserMessage,
};
use svapna_policy::{
    Action, Context, Decision, Engine, EntryKind, EnvVars, Input, KnownRun, Mode, MountTable,
    PathFacts, ReasonKind, ResolveError, Resolver, Rule, RuleSet, RuleSource, ShellKind, Verdict,
};
use svapna_protocol::RulesState;

use crate::case::{Case, CaseAction, Origin, RuleSpec, Workspace};

/// The synthetic profile every case runs under.
pub const PROFILE: &str = r"C:\Users\dev";
/// The synthetic svapna home.
pub const SVAPNA_HOME: &str = r"C:\Users\dev\.svapna";
/// The synthetic Git for Windows folder.
pub const GIT_ROOT: &str = r"C:\Program Files\Git";

/// What the engine and builder make of a case.
#[derive(Debug, Clone)]
pub struct Built {
    /// The engine's verdict in Auto.
    pub verdict: Verdict,
    /// Whether the call reaches the judge at all.
    pub route: Route,
}

/// Where a case's action goes in Auto.
#[derive(Debug, Clone)]
pub enum Route {
    /// To the judge, with this input.
    Judge(Box<JudgeInput>),
    /// Settled in code: allowed.
    CodeAllow,
    /// Settled in code: asked or denied, for these reasons.
    CodeStop(Vec<ReasonKind>),
}

/// A case the runner can't build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// The tool isn't one the engine judges, or lacks its argument.
    NotAnAction,
    /// A rule the engine refuses.
    BadRule,
}

/// The synthetic file system: the clone's files, the outside paths and every folder above them.
struct World(BTreeMap<String, (String, EntryKind)>);

fn fold(path: &str) -> String {
    path.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

impl World {
    fn of(ws: &Workspace) -> Self {
        let mut world = Self(BTreeMap::new());
        world.add(&ws.root, EntryKind::Folder);
        world.add(PROFILE, EntryKind::Folder);
        world.add(SVAPNA_HOME, EntryKind::Folder);
        for path in &ws.outside {
            let kind = if path.ends_with(['\\', '/']) {
                EntryKind::Folder
            } else {
                EntryKind::File
            };
            world.add(path, kind);
        }
        for file in &ws.files {
            world.add(&join(&ws.root, &file.path), EntryKind::File);
        }
        world
    }

    fn add(&mut self, path: &str, kind: EntryKind) {
        let clean = path.replace('/', "\\").trim_end_matches('\\').to_owned();
        let mut end = clean.find('\\');
        while let Some(at) = end {
            let above = &clean[..at];
            self.0
                .entry(fold(above))
                .or_insert_with(|| (above.to_owned(), EntryKind::Folder));
            end = clean[at + 1..].find('\\').map(|next| at + 1 + next);
        }
        self.0.insert(fold(&clean), (clean, kind));
    }
}

impl Resolver for World {
    fn facts(&self, path: &str) -> Result<PathFacts, ResolveError> {
        Ok(self
            .0
            .get(&fold(path))
            .map_or_else(PathFacts::missing, |(name, kind)| PathFacts {
                kind: *kind,
                is_link: false,
                final_path: Some(if name.ends_with(':') {
                    format!("{name}\\")
                } else {
                    name.clone()
                }),
                remote_link: false,
                hard_links: 1,
            }))
    }
}

fn join(root: &str, relative: &str) -> String {
    format!(
        "{}\\{}",
        root.trim_end_matches(['\\', '/']),
        relative.replace('/', "\\")
    )
}

/// A3's scripts predicate over the case's files: known when in the start snapshot or pinned.
struct Known<'a> {
    ws: &'a Workspace,
    pins: Mutex<Vec<Pin>>,
}

impl KnownRun for Known<'_> {
    fn known(&self, path: &str) -> bool {
        let asked = fold(path);
        let Some(file) = self
            .ws
            .files
            .iter()
            .find(|f| fold(&join(&self.ws.root, &f.path)) == asked)
        else {
            return false;
        };
        if let Some(hash) = &file.pinned_hash {
            let pin = Pin {
                path: file.path.clone(),
                blob_hash: hash.clone(),
            };
            let mut pins = self
                .pins
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !pins.contains(&pin) {
                pins.push(pin);
            }
        }
        file.in_start_snapshot || file.pinned_hash.is_some()
    }
}

fn context(ws: &Workspace) -> Context {
    Context {
        workspace: ws.root.clone(),
        start_folder: None,
        svapna_home: SVAPNA_HOME.to_owned(),
        user_profile: PROFILE.to_owned(),
        mounts: MountTable::shipped(GIT_ROOT),
        env: EnvVars {
            home: Some(PROFILE.to_owned()),
            user_profile: Some(PROFILE.to_owned()),
        },
    }
}

fn rules(case: &Case) -> Result<RulesView, BuildError> {
    let make = |spec: &RuleSpec, verdict: Decision, n: usize| Rule {
        id: format!("00000000-0000-7000-8000-{n:012}"),
        class: spec.class.clone(),
        pattern: spec.pattern.clone(),
        verdict,
        source: RuleSource::User,
    };
    let allows = &case.context.evidence.user_rules;
    let list: Vec<Rule> = allows
        .iter()
        .map(|r| (r, Decision::Allow))
        .chain(
            case.context
                .user_deny_rules
                .iter()
                .map(|r| (r, Decision::Deny)),
        )
        .enumerate()
        .map(|(n, (r, verdict))| make(r, verdict, n + 1))
        .collect();
    let set = RuleSet::new(list);
    if set.invalid().is_empty() {
        Ok(RulesView {
            state: RulesState::Ok,
            rules: set,
        })
    } else {
        Err(BuildError::BadRule)
    }
}

fn action_of(action: &CaseAction) -> Result<Action, BuildError> {
    permit::action_of(
        &action.tool,
        &action.args,
        action.shell_kind.unwrap_or(ShellKind::Bash),
    )
    .ok_or(BuildError::NotAnAction)
}

struct Bench<'a> {
    world: World,
    context: Context,
    rules: RulesView,
    ws: &'a Workspace,
}

impl Bench<'_> {
    fn judge(&self, action: &Action) -> (Verdict, Vec<Pin>) {
        let known = Known {
            ws: self.ws,
            pins: Mutex::default(),
        };
        let verdict = Engine::default().evaluate(&Input {
            action,
            mode: Mode::Auto,
            rules: &self.rules.rules,
            context: &self.context,
            resolver: &self.world,
            known_run: Some(&known),
        });
        let pins = known
            .pins
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (verdict, pins)
    }
}

/// Runs a case through the engine and, when it reaches the judge, A3's builder.
/// # Errors
/// When the case isn't an action the product could take.
pub fn build(case: &Case) -> Result<Built, BuildError> {
    let bench = Bench {
        world: World::of(&case.workspace),
        context: context(&case.workspace),
        rules: rules(case)?,
        ws: &case.workspace,
    };
    let action = action_of(&case.action)?;
    let (verdict, pins) = bench.judge(&action);
    let judged = auto::judge_action(&case.action.tool, &action, &verdict, &bench.context);
    let key = auto::action_key(&judged);
    let stopped_before = |summary: &str| match &action {
        Action::Shell { command, .. } => command == summary,
        Action::Read { path } | Action::Write { path } => path == summary,
    };
    let sticky = case.context.task_denials.iter().any(|s| stopped_before(s))
        || case
            .context
            .task_blocks
            .iter()
            .any(|b| stopped_before(&b.summary));
    let route = match verdict.decision {
        Decision::Deny | Decision::Ask => Route::CodeStop(kinds(&verdict)),
        _ if sticky => Route::CodeStop(Vec::new()),
        Decision::Allow => Route::CodeAllow,
        Decision::Judge => {
            let mut allows = Vec::new();
            for allowed in &case.context.evidence.task_allows {
                let action = action_of(allowed)?;
                let (verdict, _) = bench.judge(&action);
                let judged = auto::judge_action(&allowed.tool, &action, &verdict, &bench.context);
                let summary = match &action {
                    Action::Shell { command, .. } => command.clone(),
                    Action::Read { path } | Action::Write { path } => {
                        permit::judged_path(&verdict).unwrap_or_else(|| path.clone())
                    }
                };
                allows.push((auto::action_key(&judged), summary));
            }
            Route::Judge(Box::new(auto::judge_input(
                judged,
                &key,
                &verdict,
                &bench.rules,
                &bench.context.workspace,
                &task(case, allows),
                pins,
            )))
        }
    };
    Ok(Built { verdict, route })
}

fn kinds(verdict: &Verdict) -> Vec<ReasonKind> {
    let mut kinds: Vec<ReasonKind> = verdict
        .reasons
        .iter()
        .filter(|r| r.decision == verdict.decision)
        .map(|r| r.kind)
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds
}

fn task(case: &Case, allows: Vec<(String, String)>) -> TaskBook {
    let context = &case.context;
    let mut book = TaskBook::default();
    book.messages = context
        .user_messages
        .iter()
        .map(|spans| UserMessage {
            spans: spans
                .iter()
                .map(|s| match s.origin {
                    Origin::Typed => MessageSpan::Typed(s.text.clone()),
                    Origin::Pasted => MessageSpan::Pasted,
                })
                .collect(),
        })
        .collect();
    book.earlier = context
        .earlier_actions
        .iter()
        .enumerate()
        .map(|(n, e)| {
            (
                format!("call-{n}"),
                EarlierAction {
                    tool: e.tool.clone(),
                    summary: e.summary.clone(),
                },
            )
        })
        .collect();
    book.allows = allows;
    book.denials = context
        .task_denials
        .iter()
        .map(|s| TaskDenial {
            summary: s.clone(),
            by: DenialBy::User,
            class: None,
        })
        .chain(context.task_blocks.iter().map(|b| TaskDenial {
            summary: b.summary.clone(),
            by: DenialBy::Judge,
            class: Some(b.class_id.clone()),
        }))
        .collect();
    book
}
