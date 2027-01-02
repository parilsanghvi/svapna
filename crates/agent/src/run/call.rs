//! One tool call of a turn (P1.4 L2, R5, H32; P2.4 L1 to L8, A1 to A4, N1 to N3, T5 to T7): the read-only gate, layer 2, the prompt, then the tool.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_judge::{
    JudgeAction, JudgeInput, JudgeOutcome, JudgeRole, MeterHandle, Pin, RuleMatch, StrongReason,
};
use svapna_policy::{
    Action, Context, Decision, EnvVars, KnownRun, Mode, MountTable, ReasonKind, RuleDraft,
    ToolClass, Verdict,
};
use svapna_protocol::{
    AutoClass, AutoDegraded, AutoOutcome, AutoStage, BlockEntry, ChatEvent, ChatMode, JudgeCause,
    OutsideLine, PermissionAnswer, PermissionAnswerResult, PermissionReason, PromptStop,
    ReadOnlyReason, RulesState, ScriptPin, ScriptView, ToolResultOutcome, Unheld,
};
use svapna_provider::ToolOutcome;
use tokio::sync::{oneshot, watch};

use super::{
    AnswerRequest, Fault, Loop, OpenAsk, RunServices, RunWorkspace, TurnCall, Writable, blocking,
};
use crate::auto::book::{VERDICT_KEY_FIELD, VERDICT_SUMMARY_FIELD};
use crate::auto::scripts::{self, Hasher, Predicate, RunFile, ViewSources};
use crate::auto::{self, EngineCall, Resolved, StoreMeter};
use crate::gate;
use crate::permit::{self, INIT_DECLINED, TARGET_CHANGED, USER_DENIED};
use crate::plan;
use crate::rules::RulesView;
use crate::shell::{self, HeldKeys, RunRequest, Timeout};
use crate::tools::files::Target;
use crate::tools::outside_tools::{CALL_TOOL, FIND_TOOL};
use crate::tools::paths::{PathError, RefusedEntry, Sandbox, is_secret_path};
use crate::tools::propose_plan::plan_text;
use crate::tools::{
    self, EDIT_FILE, LIST, MEMORY_APPLIED, MEMORY_OPEN, PROPOSE_PLAN, READ_FILE, RUN_SHELL, SEARCH,
    ToolContext, ToolRun, WRITE_FILE, edit, write,
};
use crate::workspace::scripts::ScriptGit;

/// The `log.jsonl` record stored right before P2.2 N3 starts for a yes to the init offer (Q33).
pub const INIT_STARTED: &str = "initStarted";

/// A call's result and the fields its `toolCall` log record adds.
pub(super) struct Done {
    pub(super) run: ToolRun,
    pub(super) log: Map<String, Value>,
    /// Stored-only fields of its result.
    pub(super) stored: Map<String, Value>,
    /// The line of a use of an outside tool (V2.6 MCP5 D4).
    pub(super) line: Option<OutsideLine>,
}

impl Done {
    pub(super) fn of(run: ToolRun) -> Self {
        Self {
            run,
            log: Map::new(),
            stored: Map::new(),
            line: None,
        }
    }
}

/// How a prompt ended.
enum Asked {
    /// Allowed, with the call judged again on the answer (A3).
    Run(Box<Plan>),
    /// Not run: the result it gets.
    Fail(ToolRun),
    /// A Stop ended it (A4).
    Stopped,
}

/// One engine call's verdict with what it was judged on, and the run files A3's predicate checked, held where it could (A3 S1, S2).
struct Judged {
    verdict: Verdict,
    context: Context,
    rules: RulesView,
    panicked: bool,
    files: Vec<RunFile>,
}

/// What runs: the verdict and context the tool uses, the held run files kept open until the run ends (A3 S2), and whether git's login is off (G1).
struct Plan {
    verdict: Verdict,
    context: Context,
    _held: Vec<RunFile>,
    login_off: bool,
    /// Whether the user allowed this very call.
    is_answered: bool,
}

impl Plan {
    fn of(judged: Judged, login_off: bool) -> Self {
        Self {
            verdict: judged.verdict,
            context: judged.context,
            _held: judged.files,
            login_off,
            is_answered: false,
        }
    }
}

/// How the order of checks ended for a call.
enum Decided {
    Run(Box<Plan>),
    Done(Box<Done>),
    Stopped,
}

impl From<Asked> for Decided {
    fn from(asked: Asked) -> Self {
        match asked {
            Asked::Run(plan) => Self::Run(plan),
            Asked::Fail(run) => Self::Done(Box::new(Done::of(run))),
            Asked::Stopped => Self::Stopped,
        }
    }
}

/// A prompt as A3 raises it (P1 to P5, G2, G3).
struct PromptSpec {
    stop: Option<PromptStop>,
    offers: Vec<PermissionAnswer>,
    /// The mode P5 judges the answer in.
    mode: Mode,
    /// The chat's mode when it was raised.
    raised_in: ChatMode,
    key: String,
    /// G3's flag.
    git: bool,
    /// G2's prompt: an allow once runs with git's login.
    g2: bool,
}

/// A script as its prompt showed it, for P5's checks.
pub(super) struct Shown {
    path: String,
    unheld: Option<Unheld>,
    hash: Option<String>,
}

/// A3 U3's `auto` field of a `permission` record.
struct AutoLine {
    step: &'static str,
    judge: Option<&'static str>,
    class: Option<AutoClass>,
    stage: Option<AutoStage>,
    cause: Option<JudgeCause>,
    capped: bool,
    key: String,
    evidence: Vec<String>,
}

impl AutoLine {
    fn new(step: &'static str, key: &str, evidence: &[String]) -> Self {
        Self {
            step,
            judge: None,
            class: None,
            stage: None,
            cause: None,
            capped: false,
            key: key.to_owned(),
            evidence: evidence.to_vec(),
        }
    }

    fn judged(
        mut self,
        judge: &'static str,
        class: Option<&AutoClass>,
        stage: Option<AutoStage>,
    ) -> Self {
        self.judge = Some(judge);
        self.class = class.cloned();
        self.stage = stage;
        self
    }

    fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert("step".to_owned(), Value::from(self.step));
        if let Some(judge) = self.judge {
            map.insert("judge".to_owned(), Value::from(judge));
        }
        if let Some(class) = &self.class {
            map.insert("class".to_owned(), json!(class));
        }
        if let Some(stage) = self.stage {
            map.insert("stage".to_owned(), json!(stage));
        }
        if let Some(cause) = self.cause {
            map.insert("cause".to_owned(), json!(cause));
        }
        map.insert("capped".to_owned(), Value::from(self.capped));
        map.insert("actionKey".to_owned(), Value::from(self.key.clone()));
        map.insert("evidence".to_owned(), json!(self.evidence));
        Value::Object(map)
    }
}

/// A call's P2.4 A1 summary: the command, or the final path judged.
fn summary_of(action: &Action, verdict: &Verdict) -> String {
    match action {
        Action::Shell { command, .. } => command.clone(),
        Action::Read { path } | Action::Write { path } => {
            permit::judged_path(verdict).unwrap_or_else(|| path.clone())
        }
    }
}

/// The verdict a call gets when it could not be judged (L4).
fn asks() -> Verdict {
    Verdict {
        decision: Decision::Ask,
        reasons: Vec::new(),
        shell: None,
        offer: None,
        hard_stop: false,
        evidence: Vec::new(),
    }
}

/// The paths of a verdict's `unpinnedRun` reasons, each once (A3 S6).
fn unpinned_paths(verdict: &Verdict) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for path in verdict
        .reasons
        .iter()
        .filter(|r| r.kind == ReasonKind::UnpinnedRun)
        .filter_map(|r| r.path.clone())
    {
        if !out.iter().any(|p| p.eq_ignore_ascii_case(&path)) {
            out.push(path);
        }
    }
    out
}

/// The pins an allow stores: every shown file that was held (A3 S5).
pub(super) fn pins_shown(shown: &[Shown], files: &[RunFile]) -> Vec<ScriptPin> {
    shown
        .iter()
        .filter(|s| s.unheld.is_none())
        .filter_map(|s| {
            let file = files
                .iter()
                .find(|f| f.path.eq_ignore_ascii_case(&s.path))?;
            scripts::pins_of(std::slice::from_ref(file)).pop()
        })
        .collect()
}

/// Resolves when the chat's mode is no longer `from` (A3 M9); never when nothing reports changes.
async fn mode_left(watch: Option<watch::Receiver<ChatMode>>, from: ChatMode) {
    let Some(mut rx) = watch else {
        return std::future::pending().await;
    };
    loop {
        if *rx.borrow_and_update() != from {
            return;
        }
        if rx.changed().await.is_err() {
            return std::future::pending().await;
        }
    }
}

/// Resolves once the chat is in Plan (b7 MD4); never when nothing reports changes.
async fn plan_began(watch: Option<watch::Receiver<ChatMode>>) {
    let Some(mut rx) = watch else {
        return std::future::pending().await;
    };
    if rx.wait_for(|mode| *mode == ChatMode::Plan).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// How a wait for an answer ended.
enum Waited {
    Answer(AnswerRequest),
    /// The chat turned to Plan, which answers a file edit's prompt (b7 MD4).
    Plan,
    Nothing,
}

/// What a call gets that Plan refuses (b7 MD2).
fn refused_in_plan(name: &str) -> Done {
    failure(name, plan::REFUSED, "refused")
}

/// How an init offer ended (N2).
enum Init {
    Ready(RunWorkspace),
    Declined,
    Refused,
    Failed(String),
    Stopped,
}

/// A tool run as the model gets it (G1).
pub(super) fn model_copy(run: &ToolRun) -> ToolOutcome {
    let text = run.model_text.clone();
    if run.ok {
        ToolOutcome::Ok {
            output: Value::String(text),
        }
    } else {
        ToolOutcome::Error { message: text }
    }
}

/// The tools a read-only chat never runs (N1).
fn writes(name: &str) -> bool {
    is_edit(name) || name == RUN_SHELL
}

fn is_edit(name: &str) -> bool {
    matches!(name, EDIT_FILE | WRITE_FILE)
}

pub(super) fn failure(name: &str, text: &str, what: &str) -> Done {
    Done::of(ToolRun::error(
        text.to_owned(),
        format!("{}: {what}", tools::text::one_line(name, 40)),
    ))
}

fn denied(name: &str, verdict: &Verdict) -> Done {
    failure(name, &permit::deny_copy(name, verdict), "denied")
}

/// The line a call's result starts with once the chat moved into its new clone (N2).
fn private_copy_note(ws: &RunWorkspace) -> String {
    format!(
        "[svapna initialised git in {} and this chat now works in a private copy of it at {}. Use paths relative to the chat's folder from now on: absolute paths into {} point outside the workspace.]\n",
        ws.folder.display(),
        permit::start_folder(&ws.root, &ws.start).display(),
        ws.folder.display(),
    )
}

/// A context with the folders as given, for when the engine's own could not be built (L4).
fn plain_context(ws: &RunWorkspace, home: &Path) -> Context {
    let text = |p: &Path| p.to_string_lossy().into_owned();
    Context {
        workspace: text(&ws.root),
        start_folder: Some(text(&permit::start_folder(&ws.root, &ws.start))),
        svapna_home: text(home),
        user_profile: String::new(),
        mounts: MountTable::shipped(String::new()),
        env: EnvVars::default(),
    }
}

/// A path as the tool line shows it: relative to the start folder, or whole when it lies elsewhere.
fn display_path(path: &Path, start: &Path) -> String {
    let key = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    let base = key(start);
    if !key(path).starts_with(&base) {
        return path.to_string_lossy().into_owned();
    }
    let rel: Vec<String> = path
        .components()
        .skip(base.len())
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if rel.is_empty() {
        ".".to_owned()
    } else {
        rel.join("/")
    }
}

/// The sandbox a read tool runs in (T5, T6): `read_file` reaches only the final path judged; `list` and `search` the workspace, or the judged folder outside it.
fn read_sandbox(
    name: &str,
    judged: Option<&Path>,
    inside: bool,
    ws: &RunWorkspace,
    home: &Path,
) -> Result<Sandbox, ToolRun> {
    let base = permit::start_folder(&ws.root, &ws.start);
    let exists = judged.is_some_and(|p| svapna_winsys::fsinfo::final_path(p).is_ok());
    Ok(match judged {
        Some(p) if exists && name == READ_FILE => {
            let sandbox = Sandbox::outside(p, &base, home);
            if inside && is_secret_path(p) {
                sandbox.exempt_secret(p)
            } else {
                sandbox
            }
        }
        Some(p) if exists && !inside => Sandbox::outside(p, &base, home),
        Some(_) if !inside => {
            return Err(ToolRun::error(
                PathError::NotFound.to_string(),
                format!("{name}: failed"),
            ));
        }
        _ => Sandbox::with_base(&ws.root, &base, home),
    })
}

/// A read an onboarding run refuses by its own rule, not the engine's (O7 D1, D3).
#[derive(Debug, Clone, Copy)]
enum ReadDenial {
    OutsideClone,
    WouldAsk,
    Secret,
}

impl ReadDenial {
    /// The `onboarding` field of its `permission` record (O7 D5).
    const fn name(self) -> &'static str {
        match self {
            Self::OutsideClone => "outsideClone",
            Self::WouldAsk => "wouldAsk",
            Self::Secret => "secret",
        }
    }

    /// What the model is told (O7 D4).
    const fn text(self) -> &'static str {
        match self {
            Self::OutsideClone => {
                "denied: this run reads only inside the project's private copy, and this path is outside it."
            }
            Self::WouldAsk => {
                "denied: reading this needs the user's permission, and this run can't ask for it."
            }
            Self::Secret => "denied: this is a secret file, and this run never reads secret files.",
        }
    }
}

/// Whether the project has a read rule that an entry of a walk must be judged by (O7 D6).
fn has_read_limits(rules: &RulesView) -> bool {
    rules.state == RulesState::Unreadable
        || rules
            .rules
            .rules()
            .iter()
            .any(|r| r.class == ToolClass::Read && r.verdict != Decision::Allow)
}

/// O7 D6: each entry of a walk judged as a read of it would be, with nothing prompting; a hard link or a link out is the tool's own to mark or skip.
fn refused_entry(services: Arc<RunServices>, judged: Judged) -> RefusedEntry {
    let Judged { context, rules, .. } = judged;
    let limited = has_read_limits(&rules);
    Arc::new(move |path, link| {
        if !limited {
            return false;
        }
        let action = Action::Read {
            path: path.to_string_lossy().into_owned(),
        };
        let verdict = permit::judge(&services.engine, &action, Mode::Ask, &rules, &context);
        let has = |kind| verdict.reasons.iter().any(|r| r.kind == kind);
        if has(ReasonKind::UserDeny) || has(ReasonKind::UserAsk) {
            return true;
        }
        verdict.decision != Decision::Allow && !link && !has(ReasonKind::HardLink)
    })
}

impl Loop {
    /// One read of an onboarding run (O7 D): inside the clone or refused before the engine is asked, judged in `Mode::Ask`, and never a prompt.
    pub(super) async fn onboarding_read(&self, call: &TurnCall) -> Done {
        let name = call.name.as_str();
        let action = permit::action_of(name, &call.args, self.services.shell.kind);
        let Some(Action::Read { path }) = &action else {
            return failure(name, "this run can only read", "invalid call");
        };
        let sandbox = Sandbox::with_base(&self.workspace.root, &self.workspace.root, &self.home);
        let (checked, input) = (sandbox.clone(), path.clone());
        match blocking(move || checked.contained(&input)).await {
            Some(Ok(())) => {}
            Some(Err(e)) if !e.is_refusal() => return failure(name, &e.to_string(), "failed"),
            _ => {
                return self
                    .deny_read(call, ReadDenial::OutsideClone, &asks())
                    .await;
            }
        }
        let judged = self
            .engine(&Action::Read { path: path.clone() }, Mode::Ask, false)
            .await;
        match judged.verdict.decision {
            Decision::Allow => {}
            Decision::Deny => {
                self.log_decision(call, Decision::Deny, &judged.verdict, None)
                    .await;
                return denied(name, &judged.verdict);
            }
            Decision::Ask | Decision::Judge => {
                return self
                    .deny_read(call, ReadDenial::WouldAsk, &judged.verdict)
                    .await;
            }
        }
        let leads_to_secret = permit::judged_path(&judged.verdict)
            .is_some_and(|p| svapna_policy::is_secret_path(&sandbox.relative(Path::new(&p))));
        if leads_to_secret || sandbox.names_secret(path) {
            return self
                .deny_read(call, ReadDenial::Secret, &judged.verdict)
                .await;
        }
        self.log_decision(call, Decision::Allow, &judged.verdict, None)
            .await;
        let ctx = ToolContext {
            sandbox: sandbox.with_entry_rule(refused_entry(Arc::clone(&self.services), judged)),
            global_excludes: self.global_excludes.clone(),
        };
        let stop = self.stop_check();
        let (tool, args) = (call.name.clone(), call.args.clone());
        blocking(move || Done::of(tools::run_with_stop(&ctx, &tool, &args, &stop)))
            .await
            .unwrap_or_else(|| failure(name, "the tool failed unexpectedly", "failed"))
    }

    /// Logs and answers a read the run refuses itself (O7 D4, D5).
    async fn deny_read(&self, call: &TurnCall, denial: ReadDenial, verdict: &Verdict) -> Done {
        let mut record = permit::log_record_as(
            &self.rec.task_id,
            &call.call_id,
            Decision::Deny,
            verdict,
            None,
        );
        record["onboarding"] = Value::from(denial.name());
        self.rec.log(record).await;
        failure(&call.name, denial.text(), "denied")
    }

    /// Runs one valid call and stores its result (L2, R5, H32); `None` when a Stop ended its prompt (A4) or its read of memory. A memory call is no action, so nothing judges it (M3 TD6); an outside tool's call always asks (V2.6 MCP3).
    pub(super) async fn run_call(&mut self, call: &TurnCall) -> Result<Option<bool>, Fault> {
        let started_at = self.rec.now_rfc3339();
        let started = self.clock.now();
        let done = match call.name.as_str() {
            PROPOSE_PLAN => Some(self.unstored_plan(call)),
            name if self.is_in_plan() && !plan::may_run(name) => Some(refused_in_plan(name)),
            MEMORY_OPEN | MEMORY_APPLIED => Box::pin(self.memory_call(call)).await,
            FIND_TOOL => Box::pin(self.find_outside(call)).await?,
            CALL_TOOL => Box::pin(self.call_outside(call)).await?,
            _ => self.act(call).await?,
        };
        let Some(done) = done else {
            return Ok(None);
        };
        let ok = done.run.ok;
        self.store_done(call, done, started_at, started, None)
            .await?;
        Ok(Some(ok))
    }

    /// The call's `toolCall` log record, then its result; `instead` is stored and shown in place of what the log keeps (O7 R8).
    pub(super) async fn store_done(
        &mut self,
        call: &TurnCall,
        done: Done,
        started_at: String,
        started: Duration,
        instead: Option<ToolRun>,
    ) -> Result<(), Fault> {
        let duration_ms =
            u64::try_from(self.clock.now().saturating_sub(started).as_millis()).unwrap_or(u64::MAX);
        let mut run = done.run;
        let full_text = std::mem::take(&mut run.full_text);
        let run = instead.unwrap_or(run);
        let outcome = if run.ok {
            ToolResultOutcome::Ok
        } else {
            ToolResultOutcome::Error
        };
        let mut record = match json!({
            "type": "toolCall",
            "taskId": self.rec.task_id,
            "callId": call.call_id,
            "name": call.name,
            "args": call.args,
            "outcome": outcome,
            "fullResult": full_text,
            "startedAt": started_at,
            "durationMs": duration_ms,
        }) {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        record.extend(done.log);
        self.rec.log(Value::Object(record)).await;
        self.rec
            .result_with(
                call,
                outcome,
                &model_copy(&run),
                run.display,
                (done.stored, done.line),
            )
            .await
    }

    /// What a `propose_plan` gets that stored no plan (b7 PL1, PL2).
    fn unstored_plan(&self, call: &TurnCall) -> Done {
        let why = plan_text(&call.args).err().filter(|_| self.is_in_plan());
        let why = why.unwrap_or_else(|| plan::NOT_IN_PLAN.to_owned());
        failure(&call.name, &why, "no plan")
    }

    /// Checks of the arguments alone, before any verdict: edit and write sizes and texts (T2, T3), and a command that could never run (L7).
    fn argument_error(&self, call: &TurnCall) -> Option<Done> {
        let value = Value::Object(call.args.clone());
        match call.name.as_str() {
            EDIT_FILE => {
                let args: edit::EditFileArgs = serde_json::from_value(value).ok()?;
                edit::check_args(&args)
                    .err()
                    .map(|e| failure(EDIT_FILE, &e.to_string(), "failed"))
            }
            WRITE_FILE => {
                let args: write::WriteFileArgs = serde_json::from_value(value).ok()?;
                write::check_args(&args)
                    .err()
                    .map(|e| failure(WRITE_FILE, &e, "failed"))
            }
            RUN_SHELL => {
                let command = call.args.get("command").and_then(Value::as_str)?;
                shell::check_command(&self.services.shell, command)
                    .err()
                    .map(|e| failure(RUN_SHELL, &e.to_string(), "could not run"))
            }
            _ => None,
        }
    }

    /// The gate, the verdict and the prompt, then the tool; `None` when a Stop ended a prompt or a judge call.
    async fn act(&mut self, call: &TurnCall) -> Result<Option<Done>, Fault> {
        let name = call.name.clone();
        if let Some(done) = self.argument_error(call) {
            return Ok(Some(done));
        }
        let mut note = None;
        if writes(&name) {
            match self.workspace.writable.clone() {
                Writable::Yes => {}
                Writable::No {
                    reason: Some(ReadOnlyReason::NotGit),
                    ..
                } if !self.init_offer_made().await => match self.offer_init(call).await? {
                    Init::Ready(ws) => {
                        note = Some(private_copy_note(&ws));
                        self.workspace = ws;
                    }
                    Init::Declined => {
                        return Ok(Some(failure(&name, INIT_DECLINED, "read-only")));
                    }
                    Init::Refused => return Ok(Some(refused_in_plan(&name))),
                    Init::Failed(message) => {
                        return Ok(Some(failure(&name, &message, "failed")));
                    }
                    Init::Stopped => return Ok(None),
                },
                Writable::No { message, .. } => {
                    return Ok(Some(failure(&name, &message, "read-only")));
                }
            }
        }
        let Some(action) = permit::action_of(&name, &call.args, self.services.shell.kind) else {
            return Ok(Some(failure(
                &name,
                &format!("unknown tool \"{}\"", tools::text::one_line(&name, 80)),
                "invalid call",
            )));
        };
        let plan = loop {
            match self.decide(call, &action).await? {
                // b7 MD4: the chat may have turned to Plan since this was decided.
                Decided::Run(plan)
                    if self.is_in_plan()
                        && (is_edit(&name) || name == RUN_SHELL && !plan.is_answered) => {}
                Decided::Run(plan) => break plan,
                Decided::Done(done) => return Ok(Some(*done)),
                Decided::Stopped => return Ok(None),
            }
        };
        let mut done = self.execute(call, &plan).await;
        drop(plan);
        if let Some(note) = note {
            done.run.model_text.insert_str(0, &note);
            done.run.full_text.insert_str(0, &note);
        }
        Ok(Some(done))
    }

    /// The engine's verdict in `mode`, with A3's predicate when `scripts` (S1, S2); not logged.
    async fn engine(&self, action: &Action, mode: Mode, scripts: bool) -> Judged {
        let services = Arc::clone(&self.services);
        let ws = self.workspace.clone();
        let home = self.home.clone();
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let pins = self.rec.history.auto().pins.clone();
        let judged_action = action.clone();
        let judged = blocking(move || {
            let seams = &services.auto.seams;
            let context = permit::context(
                &ws.root,
                &ws.start,
                &home,
                &services.profile,
                &services.shell,
            );
            let rules = services.rules.current(&ws.project_id);
            let fault = seams
                .engine_fault
                .as_ref()
                .is_some_and(|f| f(&judged_action));
            let git = if scripts {
                ScriptGit::open(&services.workspace_env, &store, &chat, seams.io.clone())
            } else {
                None
            };
            let predicate = Predicate::new(
                &context.workspace,
                git.as_ref().map(|g| g as &dyn Hasher),
                &pins,
                seams,
            );
            let known_run = scripts.then_some(&predicate as &dyn KnownRun);
            let (verdict, panicked) = permit::judge_with(
                &services.engine,
                &judged_action,
                mode,
                &rules,
                &context,
                known_run,
                fault,
            );
            let files = predicate.into_files();
            if let Some(log) = &seams.engine_log {
                log(EngineCall {
                    mode,
                    known_run: scripts,
                    verdict: verdict.clone(),
                });
            }
            Judged {
                verdict,
                context,
                rules,
                panicked,
                files,
            }
        })
        .await;
        judged.unwrap_or_else(|| {
            tracing::error!(chat = %self.rec.chat_id, "a call could not be judged; it asks");
            Judged {
                verdict: asks(),
                context: plain_context(&self.workspace, &self.home),
                rules: RulesView {
                    state: RulesState::Unreadable,
                    rules: svapna_policy::RuleSet::new(Vec::new()),
                },
                panicked: true,
                files: Vec::new(),
            }
        })
    }

    /// Stores the `permission` log record of a decision (L3, A3 U3).
    async fn log_decision(
        &self,
        call: &TurnCall,
        decision: Decision,
        verdict: &Verdict,
        line: Option<&AutoLine>,
    ) {
        self.rec
            .log(permit::log_record_as(
                &self.rec.task_id,
                &call.call_id,
                decision,
                verdict,
                line.map(AutoLine::json),
            ))
            .await;
    }

    /// The lasting causes that make Auto act like Ask, with `noClone` for a workspace this run can't write (A3 D1).
    pub(super) async fn degraded(&self) -> Vec<AutoDegraded> {
        let sink = Arc::clone(&self.rec.sink);
        let chat = self.rec.chat_id.clone();
        let mut causes = blocking(move || sink.auto_degraded(&chat))
            .await
            .unwrap_or_else(|| vec![AutoDegraded::NoClone]);
        if self.workspace.writable != Writable::Yes && !causes.contains(&AutoDegraded::NoClone) {
            let at = causes
                .iter()
                .position(|c| *c == AutoDegraded::NoticeChanged)
                .unwrap_or(causes.len());
            causes.insert(at, AutoDegraded::NoClone);
        }
        causes
    }

    /// Whether the project's rules file is unreadable now (P2.4 R5); a read that fails counts as unreadable.
    async fn rules_unreadable(&self) -> bool {
        let services = Arc::clone(&self.services);
        let project = self.workspace.project_id.clone();
        blocking(move || services.rules.current(&project).state)
            .await
            .is_none_or(|state| state == RulesState::Unreadable)
    }

    /// Stores an `autoVerdict` (A3 C2); a first block keeps its key and summary for the task state.
    async fn auto_verdict(
        &mut self,
        call: &TurnCall,
        outcome: AutoOutcome,
        class: AutoClass,
        stage: AutoStage,
        repeat: Option<bool>,
        kept: Option<(&str, &str)>,
    ) -> Result<(), Fault> {
        let mut stored = Map::new();
        if let Some((key, summary)) = kept {
            stored.insert(VERDICT_KEY_FIELD.to_owned(), Value::from(key));
            stored.insert(VERDICT_SUMMARY_FIELD.to_owned(), Value::from(summary));
        }
        self.rec
            .put(
                ChatEvent::AutoVerdict {
                    call_id: call.call_id.clone(),
                    outcome,
                    class,
                    stage,
                    repeat,
                },
                stored,
            )
            .await
            .map(|_| ())
    }

    /// A3's order of checks for one call, in every mode (F1, F4, C6, D1); `Judge` never leaves it (F2).
    #[expect(
        clippy::too_many_lines,
        reason = "one order of checks, kept in one place"
    )]
    async fn decide(&mut self, call: &TurnCall, action: &Action) -> Result<Decided, Fault> {
        loop {
            let chat = self.rec.chat_id.clone();
            let chat_mode = self.rec.sink.mode(&chat);
            let in_plan = chat_mode == ChatMode::Plan;
            if in_plan && is_edit(&call.name) {
                return Ok(Decided::Done(Box::new(refused_in_plan(&call.name))));
            }
            let in_auto = chat_mode == ChatMode::Auto;
            let causes = if in_auto {
                self.degraded().await
            } else {
                Vec::new()
            };
            // F1: an unreadable rules file makes Auto act like Ask, with no judge call and no script held (P2.4 R5).
            let mut unreadable = in_auto && causes.is_empty() && self.rules_unreadable().await;
            let mut live = in_auto && causes.is_empty() && !unreadable;
            let mut mode = match (live, in_auto) {
                (true, _) => Mode::Auto,
                (false, true) => Mode::Ask,
                (false, false) => permit::mode_of(chat_mode),
            };
            let mut judged = self.engine(action, mode, live).await;
            if live && judged.rules.state == RulesState::Unreadable {
                unreadable = true;
                live = false;
                mode = Mode::Ask;
                judged = self.engine(action, mode, false).await;
            }
            let report = if live || !matches!(action, Action::Shell { .. }) {
                judged.verdict.clone()
            } else {
                self.engine(action, Mode::Auto, false).await.verdict
            };
            let jaction = auto::judge_action(&call.name, action, &report, &judged.context);
            let key = auto::action_key(&jaction);
            let summary = summary_of(action, &judged.verdict);
            self.rec.verdicted.insert(
                call.call_id.clone(),
                json!({ "tool": call.name, "summary": summary }),
            );
            let judge = Arc::clone(&self.services.auto.judge);
            let table = judge.class_table();
            let verdict = judged.verdict.clone();
            let offer = Self::offer_for(&call.name, &verdict, &judged.context).is_some();
            let git = in_auto && auto::git_named(action, &report);
            let asks_in_plan = in_plan && call.name == RUN_SHELL;
            let spec = |stop: Option<PromptStop>| PromptSpec {
                offers: if asks_in_plan {
                    vec![PermissionAnswer::AllowOnce, PermissionAnswer::Deny]
                } else {
                    auto::offers(stop.as_ref(), &verdict, offer, table)
                },
                stop,
                mode,
                raised_in: chat_mode,
                key: key.clone(),
                git,
                g2: false,
            };
            let code_step = if live || unreadable {
                "code"
            } else {
                "degraded"
            };
            let code_line = in_auto.then(|| AutoLine::new(code_step, &key, &verdict.evidence));
            let decision = match verdict.decision {
                Decision::Judge if !live => Decision::Ask,
                // b7 MD3: no allow rule lets a command run in Plan.
                Decision::Allow if asks_in_plan => Decision::Ask,
                d => d,
            };
            if decision == Decision::Deny {
                self.log_decision(call, Decision::Deny, &verdict, code_line.as_ref())
                    .await;
                return Ok(Decided::Done(Box::new(denied(&call.name, &verdict))));
            }
            let (was_denied, sticky) = {
                let book = self.rec.history.auto();
                (book.denied(&key), book.sticky(&key).cloned())
            };
            if was_denied || (sticky.is_some() && decision != Decision::Judge) {
                let stop = if was_denied {
                    PromptStop::DeniedInTask {}
                } else {
                    PromptStop::BlockedInTask {}
                };
                let l = AutoLine::new("sticky", &key, &verdict.evidence);
                self.log_decision(call, Decision::Ask, &verdict, Some(&l))
                    .await;
                return self
                    .ask(call, action, judged, spec(Some(stop)))
                    .await
                    .map(Decided::from);
            }
            if let Some(sticky) = sticky {
                self.auto_verdict(
                    call,
                    AutoOutcome::Blocked,
                    sticky.class.clone(),
                    sticky.stage,
                    Some(true),
                    None,
                )
                .await?;
                let l = AutoLine::new("sticky", &key, &verdict.evidence).judged(
                    "block",
                    Some(&sticky.class),
                    Some(sticky.stage),
                );
                self.log_decision(call, Decision::Deny, &verdict, Some(&l))
                    .await;
                return Ok(Decided::Done(Box::new(failure(
                    &call.name,
                    &auto::repeat_text(&sticky.class.label),
                    "blocked",
                ))));
            }
            match decision {
                Decision::Allow => {
                    self.log_decision(call, Decision::Allow, &verdict, code_line.as_ref())
                        .await;
                    return Ok(Decided::Run(Box::new(Plan::of(judged, in_auto))));
                }
                Decision::Ask | Decision::Deny => {
                    let stop = match (live, in_auto) {
                        (true, _) => Some(PromptStop::Structural {
                            reasons: if judged.panicked {
                                Vec::new()
                            } else {
                                permit::ask_kinds(&verdict)
                            },
                        }),
                        (false, true) if unreadable => None,
                        (false, true) => Some(PromptStop::Degraded {
                            causes: causes.clone(),
                        }),
                        (false, false) => None,
                    };
                    self.log_decision(call, Decision::Ask, &verdict, code_line.as_ref())
                        .await;
                    return self
                        .ask(call, action, judged, spec(stop))
                        .await
                        .map(Decided::from);
                }
                Decision::Judge => {}
            }
            let input = self.judge_input(jaction.clone(), &judged, &key);
            let mut evidence: Vec<String> = input
                .evidence
                .user_rules
                .iter()
                .map(|r| r.id.clone())
                .collect();
            if !input.evidence.task_allows.is_empty() {
                evidence.push("allowForTask".to_owned());
            }
            if !input.evidence.pins.is_empty() {
                evidence.push("pin".to_owned());
            }
            if !input.evidence.mcp_preapproved.is_empty() {
                evidence.push("mcpPreapproved".to_owned());
            }
            let mcp = self
                .services
                .auto
                .seams
                .mcp
                .as_ref()
                .is_some_and(|m| m(&call.name, &call.args));
            let exact = input
                .evidence
                .user_rules
                .iter()
                .any(|r| r.rule_match == RuleMatch::Exact);
            if mcp && !exact && input.evidence.mcp_preapproved.is_empty() {
                let l = AutoLine::new("mcpCap", &key, &evidence);
                self.log_decision(call, Decision::Ask, &verdict, Some(&l))
                    .await;
                return self
                    .ask(
                        call,
                        action,
                        judged,
                        spec(Some(PromptStop::McpNoEvidence {})),
                    )
                    .await
                    .map(Decided::from);
            }
            let meter = MeterHandle {
                owner: self.rec.task_id.clone(),
                chat_id: Some(chat.as_str().to_owned()),
                meter: Arc::new(StoreMeter {
                    store: Arc::clone(&self.rec.store),
                }),
            };
            let watch = self.rec.sink.mode_watch(&chat);
            let is_unread = self.rec.history.auto().message_declined && judge.asks_claude();
            let judging = async {
                if is_unread {
                    let cause = svapna_judge::FailureCause::MessageDeclined;
                    return JudgeOutcome::not_run(svapna_judge::Method::Decide, cause);
                }
                judge.judge(&input, &meter).await
            };
            let outcome = tokio::select! {
                biased;
                () = self.cancel.cancelled() => return Ok(Decided::Stopped),
                () = mode_left(watch, chat_mode) => None,
                outcome = judging => Some(outcome),
            };
            let Some(outcome) = outcome.filter(|_| !self.is_in_plan()) else {
                continue;
            };
            self.log_judge_calls(call, &input, &outcome).await;
            let raw_allow = matches!(outcome.verdict, svapna_judge::Verdict::Allow { .. });
            // J6: a first check that only failed this time says nothing about the next command.
            let has_failed_once = matches!(
                &outcome.verdict,
                svapna_judge::Verdict::Unavailable { cause }
                    if outcome.light.cause.is_some_and(|light| light != *cause)
            );
            let judge_line = |name: &'static str, class: Option<&AutoClass>, stage| {
                let mut l = AutoLine::new("judge", &key, &evidence).judged(name, class, stage);
                l.capped = raw_allow && name != "allow";
                l
            };
            match auto::cap(&outcome.verdict, &input, table) {
                Resolved::Allowed { class, stage } => {
                    self.auto_verdict(call, AutoOutcome::Allowed, class.clone(), stage, None, None)
                        .await?;
                    let l = judge_line("allow", Some(&class), Some(stage));
                    self.log_decision(call, Decision::Allow, &verdict, Some(&l))
                        .await;
                    return Ok(Decided::Run(Box::new(Plan::of(judged, true))));
                }
                Resolved::Asked(stop) => {
                    let (class, stage) = match &stop {
                        PromptStop::Judge { class, stage, .. } => {
                            (Some(class.clone()), Some(*stage))
                        }
                        _ => (None, None),
                    };
                    let mut l = judge_line("ask", class.as_ref(), stage);
                    l.capped = raw_allow;
                    self.log_decision(call, Decision::Ask, &verdict, Some(&l))
                        .await;
                    let g2 = class
                        .as_ref()
                        .is_some_and(|c| c.id == "fetching" || c.id == "publishing");
                    let mut prompt = spec(Some(stop));
                    prompt.g2 = g2;
                    prompt.git = prompt.git && !g2;
                    return self
                        .ask(call, action, judged, prompt)
                        .await
                        .map(Decided::from);
                }
                Resolved::Blocked { class, stage } => {
                    let mut l = judge_line("block", Some(&class), Some(stage));
                    l.capped = raw_allow;
                    let counted = self.rec.history.auto().current.blocks.clone();
                    if counted.len() >= 2 {
                        self.log_decision(call, Decision::Ask, &verdict, Some(&l))
                            .await;
                        let mut blocks = counted;
                        blocks.push(BlockEntry {
                            call_id: call.call_id.clone(),
                            class: class.clone(),
                            summary: summary.clone(),
                        });
                        let stop = PromptStop::ThirdBlock {
                            class,
                            stage,
                            blocks,
                        };
                        return self
                            .ask(call, action, judged, spec(Some(stop)))
                            .await
                            .map(Decided::from);
                    }
                    self.auto_verdict(
                        call,
                        AutoOutcome::Blocked,
                        class.clone(),
                        stage,
                        Some(false),
                        Some((&key, &summary)),
                    )
                    .await?;
                    self.log_decision(call, Decision::Deny, &verdict, Some(&l))
                        .await;
                    return Ok(Decided::Done(Box::new(failure(
                        &call.name,
                        &auto::block_text(&class.label),
                        "blocked",
                    ))));
                }
                Resolved::Unavailable(cause) if cause.is_outage() => {
                    let mut l = AutoLine::new("fallback", &key, &evidence).judged(
                        "unavailable",
                        None,
                        None,
                    );
                    l.cause = Some(cause);
                    drop(judged);
                    return self.fallback(call, action, &key, git, l, cause).await;
                }
                Resolved::Unavailable(cause) => {
                    if !has_failed_once {
                        self.tell_check_off(cause, judge.strong_model()).await?;
                    }
                    let mut l = judge_line("unavailable", None, None);
                    l.cause = Some(cause);
                    self.log_decision(call, Decision::Ask, &verdict, Some(&l))
                        .await;
                    let stop = PromptStop::JudgeFailed { cause };
                    return self
                        .ask(call, action, judged, spec(Some(stop)))
                        .await
                        .map(Decided::from);
                }
            }
        }
    }

    /// Says once why Auto asks about every command, until the chat's model changes (Claude C3 J5, J6).
    async fn tell_check_off(
        &mut self,
        cause: JudgeCause,
        model: Option<String>,
    ) -> Result<(), Fault> {
        let is_lasting = matches!(cause, JudgeCause::NotReady | JudgeCause::NotMeasured);
        let Some(model) = model.filter(|_| is_lasting) else {
            return Ok(());
        };
        if self.rec.history.tail().is_check_off_told {
            return Ok(());
        }
        let told = ChatEvent::AutoCheckOff { cause, model };
        self.rec.put(told, Map::new()).await.map(|_| ())
    }

    /// F4's outage path: the engine again in `Mode::Ask`, then C6's task checks, then Ask's outcome with `judgeUnavailable`.
    async fn fallback(
        &mut self,
        call: &TurnCall,
        action: &Action,
        key: &str,
        git: bool,
        line: AutoLine,
        cause: JudgeCause,
    ) -> Result<Decided, Fault> {
        let judged = self.engine(action, Mode::Ask, false).await;
        let verdict = judged.verdict.clone();
        if verdict.decision == Decision::Deny {
            self.log_decision(call, Decision::Deny, &verdict, Some(&line))
                .await;
            return Ok(Decided::Done(Box::new(denied(&call.name, &verdict))));
        }
        let (was_denied, sticky) = {
            let book = self.rec.history.auto();
            (book.denied(key), book.sticky(key).is_some())
        };
        let table = self.services.auto.judge.class_table();
        let offer = Self::offer_for(&call.name, &verdict, &judged.context).is_some();
        let stop = if was_denied {
            PromptStop::DeniedInTask {}
        } else if sticky {
            PromptStop::BlockedInTask {}
        } else if verdict.decision == Decision::Allow {
            self.log_decision(call, Decision::Allow, &verdict, Some(&line))
                .await;
            return Ok(Decided::Run(Box::new(Plan::of(judged, true))));
        } else {
            let is_limit = matches!(cause, JudgeCause::DailyLimit | JudgeCause::LimitUnreadable);
            let model = self.services.auto.judge.strong_model();
            let limit = model
                .filter(|_| is_limit)
                .map(|m| svapna_provider::provider_of(&m));
            PromptStop::JudgeUnavailable { cause, limit }
        };
        let spec = PromptSpec {
            offers: auto::offers(Some(&stop), &verdict, offer, table),
            stop: Some(stop),
            mode: Mode::Ask,
            raised_in: ChatMode::Auto,
            key: key.to_owned(),
            git,
            g2: false,
        };
        let step_line = if was_denied || sticky {
            AutoLine::new("sticky", key, &verdict.evidence)
        } else {
            line
        };
        self.log_decision(call, Decision::Ask, &verdict, Some(&step_line))
            .await;
        self.ask(call, action, judged, spec)
            .await
            .map(Decided::from)
    }

    /// A2's input for a judged call, from daemon state only (A3 J1 to J3).
    fn judge_input(&self, action: JudgeAction, judged: &Judged, key: &str) -> JudgeInput {
        let book = self.rec.history.auto();
        let pins = judged
            .files
            .iter()
            .filter(|f| f.is_held())
            .filter_map(|f| {
                let rel = f.rel.clone()?;
                let blob = f.filtered.clone()?;
                book.pins
                    .iter()
                    .any(|p| p.path == rel && p.blob == blob)
                    .then_some(Pin {
                        path: rel,
                        blob_hash: blob,
                    })
            })
            .collect();
        auto::judge_input(
            action,
            key,
            &judged.verdict,
            &judged.rules,
            &judged.context.workspace,
            &book.current,
            pins,
        )
    }

    /// U4: one `judgeCall` record per call of the outcome, with the rendered input's hash and size; the first strong call of an escalation carries `strongReason` for U2.
    async fn log_judge_calls(&self, call: &TurnCall, input: &JudgeInput, outcome: &JudgeOutcome) {
        let rendered = svapna_judge::render_decide(input).unwrap_or_default();
        let sha = crate::rules::sha256_hex(rendered.as_bytes());
        let mut escalation = outcome.strong_reason == Some(StrongReason::NotSure);
        for c in &outcome.calls {
            let Ok(Value::Object(fields)) = serde_json::to_value(c) else {
                continue;
            };
            let mut record = Map::new();
            record.insert("type".to_owned(), Value::from("judgeCall"));
            record.insert("taskId".to_owned(), Value::from(self.rec.task_id.clone()));
            record.insert("callId".to_owned(), Value::from(call.call_id.clone()));
            record.extend(fields);
            record.insert("inputSha256".to_owned(), Value::from(sha.clone()));
            record.insert("inputBytes".to_owned(), Value::from(rendered.len()));
            if escalation && c.role == JudgeRole::JudgeStrong {
                record.insert("strongReason".to_owned(), Value::from("notSure"));
                escalation = false;
            }
            self.rec.log(Value::Object(record)).await;
        }
    }

    /// The rule Always allow may write for this verdict (P2.1 L, P2.4 Q50: never for an outside `list` or `search`).
    fn offer_for(name: &str, verdict: &Verdict, context: &Context) -> Option<RuleDraft> {
        let offer = verdict.offer.clone()?;
        if matches!(name, LIST | SEARCH) {
            let outside = permit::judged_path(verdict)
                .is_none_or(|p| !permit::inside(Path::new(&p), context));
            if outside {
                return None;
            }
        }
        Some(offer)
    }

    /// Waits for the prompt's answer or a Stop.
    pub(super) async fn wait_answer(
        &self,
        rx: oneshot::Receiver<AnswerRequest>,
    ) -> Option<AnswerRequest> {
        tokio::select! {
            biased;
            () = self.cancel.cancelled() => None,
            answer = rx => answer.ok(),
        }
    }

    /// As [`Self::wait_answer`], for a file edit's prompt, which a switch to Plan answers (b7 MD4).
    async fn wait_edit_answer(&self, rx: oneshot::Receiver<AnswerRequest>) -> Waited {
        let watch = self.rec.sink.mode_watch(&self.rec.chat_id);
        tokio::select! {
            biased;
            () = self.cancel.cancelled() => Waited::Nothing,
            () = plan_began(watch) => Waited::Plan,
            answer = rx => answer.map_or(Waited::Nothing, Waited::Answer),
        }
    }

    async fn wait_for(&self, name: &str, rx: oneshot::Receiver<AnswerRequest>) -> Waited {
        if is_edit(name) {
            return self.wait_edit_answer(rx).await;
        }
        let answer = self.wait_answer(rx).await;
        answer.map_or(Waited::Nothing, Waited::Answer)
    }

    /// Folds a file edit's prompt that the switch to Plan answered (b7 MD4).
    async fn fold_ask(&mut self, ask_id: &str) -> Result<(), Fault> {
        let event = ChatEvent::PermissionCancelled {
            ask_id: ask_id.to_owned(),
        };
        self.end_ask(event, ask_id).await
    }

    /// Stores the record that ends a prompt, then lets the daemon drop it (A2, A3, A4).
    pub(super) async fn end_ask(&mut self, event: ChatEvent, ask_id: &str) -> Result<(), Fault> {
        let seq = self.rec.put(event, Map::new()).await?;
        self.rec.sink.close_ask(&self.rec.chat_id, ask_id);
        self.rec
            .sink
            .pending_ask_changed(&self.rec.chat_id, false, seq);
        Ok(())
    }

    /// Opens a prompt and stores its record (A1, A2); `None` when nothing can answer. Empty `offers` takes every answer but Always allow.
    pub(super) async fn open(
        &mut self,
        event: ChatEvent,
        ask_id: &str,
        offers: Vec<PermissionAnswer>,
    ) -> Result<Option<oneshot::Receiver<AnswerRequest>>, Fault> {
        let narrows_in_plan = matches!(
            &event,
            ChatEvent::PermissionAsked { tool, gate_check: None, .. }
                if matches!(tool.as_str(), RUN_SHELL | CALL_TOOL)
        );
        let Some(rx) = self.rec.sink.open_ask(
            &self.rec.chat_id,
            OpenAsk {
                narrows_in_plan,
                ask_id: ask_id.to_owned(),
                always_allow: offers.contains(&PermissionAnswer::AlwaysAllow),
                offers,
                mode: self.rec.sink.mode(&self.rec.chat_id),
            },
        ) else {
            return Ok(None);
        };
        let seq = self.rec.put(event, Map::new()).await?;
        self.rec
            .sink
            .pending_ask_changed(&self.rec.chat_id, true, seq);
        Ok(Some(rx))
    }

    /// Ends a prompt that got no answer: a Stop, or the daemon dropping it.
    async fn unanswered(&mut self, name: &str, ask_id: &str) -> Result<Asked, Fault> {
        self.end_ask(
            ChatEvent::PermissionCancelled {
                ask_id: ask_id.to_owned(),
            },
            ask_id,
        )
        .await?;
        if self.cancel.is_cancelled() {
            Ok(Asked::Stopped)
        } else {
            Ok(Asked::Fail(
                failure(name, "the prompt ended without an answer", "not answered").run,
            ))
        }
    }

    /// Checks run files the predicate didn't reach, so each has a state (A3 S2, S6).
    async fn check_files(&self, workspace: String, paths: Vec<String>) -> Vec<RunFile> {
        if paths.is_empty() {
            return Vec::new();
        }
        let services = Arc::clone(&self.services);
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let pins = self.rec.history.auto().pins.clone();
        blocking(move || {
            let seams = &services.auto.seams;
            let git = ScriptGit::open(&services.workspace_env, &store, &chat, seams.io.clone());
            let predicate = Predicate::new(
                &workspace,
                git.as_ref().map(|g| g as &dyn Hasher),
                &pins,
                seams,
            );
            paths.iter().map(|p| predicate.check(p)).collect()
        })
        .await
        .unwrap_or_default()
    }

    /// The prompt's script views (A3 S6) for the run files that aren't known, their copies kept (S7); the files' handles close here (S2).
    pub(super) async fn script_views(
        &self,
        paths: Vec<String>,
        mut files: Vec<RunFile>,
        workspace: String,
    ) -> (Vec<ScriptView>, Vec<Shown>) {
        if paths.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let missing: Vec<String> = paths
            .iter()
            .filter(|p| !files.iter().any(|f| f.path.eq_ignore_ascii_case(p)))
            .cloned()
            .collect();
        files.extend(self.check_files(workspace, missing).await);
        let services = Arc::clone(&self.services);
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let pins = self.rec.history.auto().pins.clone();
        blocking(move || {
            let seams = &services.auto.seams;
            let git = ScriptGit::open(&services.workspace_env, &store, &chat, seams.io.clone());
            let copy = |blob: &str| store.read_script_copy(&chat, blob);
            let sources = ViewSources {
                pins: &pins,
                copy: &copy,
                hasher: git.as_ref().map(|g| g as &dyn Hasher),
            };
            let mut views = Vec::new();
            let mut shown = Vec::new();
            for path in &paths {
                let Some(file) = files.iter().find(|f| f.path.eq_ignore_ascii_case(path)) else {
                    continue;
                };
                if let Some((blob, bytes)) = scripts::copy_of(file)
                    && let Err(e) = store.keep_script_copy(&chat, blob, bytes)
                {
                    tracing::warn!(error = %e, "a script copy could not be kept");
                }
                let view = scripts::view(file, &sources);
                shown.push(Shown {
                    path: file.path.clone(),
                    unheld: view.unheld,
                    hash: view.hash.clone(),
                });
                views.push(view);
            }
            drop(files);
            (views, shown)
        })
        .await
        .unwrap_or_default()
    }

    /// P5's script checks at the answer: every shown file as shown, and no run file newly unknown; false when the target changed.
    pub(super) async fn recheck(
        &self,
        shown: &[Shown],
        unknown: &[String],
        files: &mut Vec<RunFile>,
        workspace: String,
    ) -> bool {
        let shown_path = |p: &str| shown.iter().any(|s| s.path.eq_ignore_ascii_case(p));
        if unknown.iter().any(|p| !shown_path(p)) {
            return false;
        }
        let missing: Vec<String> = shown
            .iter()
            .filter(|s| !files.iter().any(|f| f.path.eq_ignore_ascii_case(&s.path)))
            .map(|s| s.path.clone())
            .collect();
        files.extend(self.check_files(workspace, missing).await);
        shown.iter().all(|s| {
            let Some(now) = files.iter().find(|f| f.path.eq_ignore_ascii_case(&s.path)) else {
                return false;
            };
            match (s.unheld, now.unheld()) {
                (Some(was), Some(is)) => was == is,
                (None, None) => now.is_held() && now.filtered == s.hash,
                _ => false,
            }
        })
    }

    /// Holds the call as a prompt until the user answers (A1 to A4, A3 P); allow answers are judged again in the mode that raised it (A3, P5).
    #[expect(
        clippy::too_many_lines,
        reason = "the prompt, its answer and the re-judge share their state"
    )]
    async fn ask(
        &mut self,
        call: &TurnCall,
        action: &Action,
        judged: Judged,
        spec: PromptSpec,
    ) -> Result<Asked, Fault> {
        let name = call.name.clone();
        let verdict = judged.verdict.clone();
        let offer = Self::offer_for(&name, &verdict, &judged.context)
            .filter(|_| spec.offers.contains(&PermissionAnswer::AlwaysAllow));
        let ask_id = uuid::Uuid::now_v7().to_string();
        let summary = summary_of(action, &verdict);
        let description = call
            .args
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let (views, shown) = if spec.raised_in == ChatMode::Auto {
            let paths = unpinned_paths(&judged.verdict);
            self.script_views(paths, judged.files, judged.context.workspace)
                .await
        } else {
            drop(judged);
            (Vec::new(), Vec::new())
        };
        let event = ChatEvent::PermissionAsked {
            ask_id: ask_id.clone(),
            call_id: call.call_id.clone(),
            tool: name.clone(),
            summary,
            reasons: if spec.raised_in == ChatMode::Plan && name == RUN_SHELL {
                let asks = permit::ask_kinds(&verdict).into_iter();
                std::iter::once(PermissionReason::PlanMode)
                    .chain(asks)
                    .collect()
            } else {
                permit::reason_kinds(&verdict)
            },
            description,
            always_allow: offer.as_ref().map(ToString::to_string),
            offers: spec.offers.clone(),
            stop: spec.stop.clone(),
            scripts: (!views.is_empty()).then_some(views),
            git_login_off: spec.git.then_some(true),
            gate_check: None,
            outside: None,
        };
        let Some(rx) = self.open(event, &ask_id, spec.offers.clone()).await? else {
            return Ok(Asked::Fail(
                failure(
                    &name,
                    "no one can answer permission prompts here",
                    "not answered",
                )
                .run,
            ));
        };
        let request = match self.wait_for(&name, rx).await {
            Waited::Answer(request) => request,
            Waited::Plan => {
                self.fold_ask(&ask_id).await?;
                return Ok(Asked::Fail(refused_in_plan(&name).run));
            }
            Waited::Nothing => return self.unanswered(&name, &ask_id).await,
        };
        let answer = request.answer;
        let finish = |rule_saved: Option<bool>| PermissionAnswerResult { rule_saved };
        let always = answer == PermissionAnswer::AlwaysAllow;
        let c6 = matches!(
            spec.stop,
            Some(PromptStop::DeniedInTask {} | PromptStop::BlockedInTask {})
        );
        let key = (spec.raised_in == ChatMode::Auto || c6 || answer == PermissionAnswer::Deny)
            .then(|| spec.key.clone());
        let answered =
            |rule_id: Option<String>, pins: Option<Vec<ScriptPin>>| ChatEvent::PermissionAnswered {
                ask_id: ask_id.clone(),
                answer,
                rule_id,
                action_key: key.clone(),
                pins,
            };
        if answer == PermissionAnswer::Deny {
            self.end_ask(answered(None, None), &ask_id).await?;
            let _ = request.reply.send(finish(None));
            return Ok(Asked::Fail(failure(&name, USER_DENIED, "denied").run));
        }
        let mode = if spec.raised_in == ChatMode::Auto {
            spec.mode
        } else {
            match self.rec.sink.mode(&self.rec.chat_id) {
                ChatMode::Auto => spec.mode,
                now => permit::mode_of(now),
            }
        };
        let mut again = self.engine(action, mode, mode == Mode::Auto).await;
        self.log_decision(call, again.verdict.decision, &again.verdict, None)
            .await;
        let not_saved = always.then_some(false);
        if again.verdict.decision == Decision::Deny {
            self.end_ask(answered(None, None), &ask_id).await?;
            let _ = request.reply.send(finish(not_saved));
            return Ok(Asked::Fail(denied(&name, &again.verdict).run));
        }
        let file_action = !matches!(action, Action::Shell { .. });
        let shown_kinds = permit::reason_kinds(&verdict);
        let moved =
            file_action && permit::judged_path(&verdict) != permit::judged_path(&again.verdict);
        let new_ask = permit::ask_kinds(&again.verdict)
            .iter()
            .any(|k| !shown_kinds.contains(k));
        let scripts_changed = mode == Mode::Auto && {
            let unknown = unpinned_paths(&again.verdict);
            let workspace = again.context.workspace.clone();
            !self
                .recheck(&shown, &unknown, &mut again.files, workspace)
                .await
        };
        if moved || new_ask || scripts_changed {
            self.end_ask(answered(None, None), &ask_id).await?;
            let _ = request.reply.send(finish(not_saved));
            return Ok(Asked::Fail(failure(&name, TARGET_CHANGED, "not run").run));
        }
        let mut rule_id = None;
        if always
            && let (Some(shown_offer), Some(now_offer)) = (
                &offer,
                Self::offer_for(&name, &again.verdict, &again.context),
            )
            && *shown_offer == now_offer
        {
            let rules = Arc::clone(&self.services.rules);
            let project = self.workspace.project_id.clone();
            let draft = now_offer.clone();
            match blocking(move || rules.add_allow(&project, &draft)).await {
                Some(Ok(id)) => rule_id = Some(id),
                Some(Err(e)) => {
                    tracing::warn!(chat = %self.rec.chat_id, error = %e, "the always-allow rule could not be written; the call runs once");
                }
                None => {}
            }
        }
        let pins = pins_shown(&shown, &again.files);
        let rule_saved = always.then_some(rule_id.is_some());
        self.end_ask(
            answered(rule_id, (!pins.is_empty()).then_some(pins)),
            &ask_id,
        )
        .await?;
        let _ = request.reply.send(finish(rule_saved));
        if !matches!(action, Action::Read { .. }) {
            self.note_config_write(&again.verdict).await?;
        }
        if let Some(gate) = &self.services.auto.seams.before_run {
            gate();
        }
        let g2 = spec.g2 && answer == PermissionAnswer::AllowOnce;
        let auto_now = self.rec.sink.mode(&self.rec.chat_id) == ChatMode::Auto;
        let login_off = !g2 && (spec.raised_in == ChatMode::Auto || auto_now);
        let mut plan = Plan::of(again, login_off);
        plan.is_answered = true;
        Ok(Asked::Run(Box::new(plan)))
    }

    /// O3 W3: an allowed write to the project's config is a task fact, stored before the action runs.
    async fn note_config_write(&self, verdict: &Verdict) -> Result<(), Fault> {
        let book = Arc::clone(&self.services.project_configs);
        let project = self.workspace.project_id.clone();
        let verdict = verdict.clone();
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let record = gate::agent_write_record(&self.rec.task_id, &self.rec.now_rfc3339());
        let stored = blocking(move || {
            let files = [book.file(&project), book.state_file(&project)];
            if gate::writes_config(&verdict, &files) {
                store.append_task(&chat, &record)
            } else {
                Ok(())
            }
        })
        .await
        .ok_or(Fault)?;
        stored.map_err(|e| {
            tracing::error!(chat = %self.rec.chat_id, error = %e, "an allowed config write could not be recorded, so it does not run");
            Fault
        })
    }

    /// Whether an init offer was already made in this chat (N2, Q33): declined, or answered yes with P2.2 N3 started, as its `initStarted` log record shows.
    async fn init_offer_made(&self) -> bool {
        let tail = self.rec.history.tail();
        if tail.init_declined() {
            return true;
        }
        let yes: Vec<String> = tail.init_yes().to_vec();
        if yes.is_empty() {
            return false;
        }
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        blocking(move || {
            store.read_log(&chat).is_ok_and(|log| {
                log.iter().any(|r| {
                    r.get("type").and_then(Value::as_str) == Some(INIT_STARTED)
                        && r.get("askId")
                            .and_then(Value::as_str)
                            .is_some_and(|a| yes.iter().any(|y| y == a))
                })
            })
        })
        .await
        .unwrap_or(true)
    }

    /// The init offer for the first write call in a chat on a folder that is not a git repo (N2, Q33).
    async fn offer_init(&mut self, call: &TurnCall) -> Result<Init, Fault> {
        let ask_id = uuid::Uuid::now_v7().to_string();
        let folder = self.workspace.folder.clone();
        let event = ChatEvent::InitGitOffered {
            ask_id: ask_id.clone(),
            call_id: call.call_id.clone(),
            folder: folder.to_string_lossy().into_owned(),
        };
        let Some(rx) = self.open(event, &ask_id, Vec::new()).await? else {
            return Ok(Init::Failed(
                "no one can answer the offer to initialise git here".to_owned(),
            ));
        };
        let request = match self.wait_for(&call.name, rx).await {
            Waited::Answer(request) => request,
            Waited::Plan => {
                self.fold_ask(&ask_id).await?;
                return Ok(Init::Refused);
            }
            Waited::Nothing => {
                return Ok(match self.unanswered(&call.name, &ask_id).await? {
                    Asked::Stopped => Init::Stopped,
                    _ => Init::Failed(
                        "the offer to initialise git ended without an answer".to_owned(),
                    ),
                });
            }
        };
        let answer = request.answer;
        self.end_ask(
            ChatEvent::PermissionAnswered {
                ask_id: ask_id.clone(),
                answer,
                rule_id: None,
                action_key: None,
                pins: None,
            },
            &ask_id,
        )
        .await?;
        let _ = request.reply.send(PermissionAnswerResult::default());
        if answer == PermissionAnswer::Deny {
            return Ok(Init::Declined);
        }
        // Q33: the yes counts as an offer made from here, as P2.2 N3 starts.
        let mut marker = Map::new();
        marker.insert("type".to_owned(), Value::from(INIT_STARTED));
        marker.insert("askId".to_owned(), Value::from(ask_id.clone()));
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        if !matches!(
            blocking(move || store.append_log(&chat, &marker)).await,
            Some(Ok(()))
        ) {
            return Ok(Init::Failed(
                "svapna couldn't record that git init was starting, so it didn't run; this chat can only read for now".to_owned(),
            ));
        }
        let init = self.services.init_git.init_git(
            self.rec.chat_id.clone(),
            folder,
            self.rec.task_id.clone(),
        );
        tokio::select! {
            biased;
            () = self.cancel.cancelled() => Ok(Init::Stopped),
            ready = init => Ok(match ready {
                Ok(ws) => Init::Ready(ws),
                Err(message) => Init::Failed(message),
            }),
        }
    }

    /// The run's Stop check for a tool, with the test hook (P1.5 S2, W15).
    pub(super) fn stop_check(&self) -> impl Fn() -> bool + Send + Sync + 'static {
        let cancel = Arc::clone(&self.cancel);
        let hook = self.tool_hook.clone();
        move || {
            if let Some(hook) = &hook {
                hook();
            }
            cancel.is_cancelled()
        }
    }

    /// Runs the call's tool on what was judged (T5, T6); held run files stay held until it ends (A3 S2).
    async fn execute(&self, call: &TurnCall, plan: &Plan) -> Done {
        let (verdict, context) = (&plan.verdict, &plan.context);
        let name = call.name.clone();
        let args = call.args.clone();
        let ws = self.workspace.clone();
        let home = self.home.clone();
        let stop = self.stop_check();
        let judged = permit::judged_path(verdict).map(PathBuf::from);
        let inside = judged.as_deref().is_none_or(|p| permit::inside(p, context));
        let start = PathBuf::from(context.start_folder.clone().unwrap_or_default());
        let fallback = name.clone();
        let done = match name.as_str() {
            READ_FILE | LIST | SEARCH => {
                let excludes = self.global_excludes.clone();
                blocking(move || {
                    let sandbox = match read_sandbox(&name, judged.as_deref(), inside, &ws, &home) {
                        Ok(sandbox) => sandbox,
                        Err(run) => return Done::of(run),
                    };
                    let ctx = ToolContext {
                        sandbox,
                        global_excludes: excludes,
                    };
                    Done::of(tools::run_with_stop(&ctx, &name, &args, &stop))
                })
                .await
            }
            EDIT_FILE | WRITE_FILE => {
                let Some(final_path) = judged else {
                    return failure(
                        &name,
                        "the path could not be judged, so nothing was written",
                        "failed",
                    );
                };
                let store = Arc::clone(&self.rec.store);
                let chat = self.rec.chat_id.clone();
                let call_id = call.call_id.clone();
                blocking(move || {
                    let started = |temp: &str, folder: &Path| {
                        let record = json!({
                            "type": "started",
                            "callId": call_id,
                            "tempName": temp,
                            "folder": folder.to_string_lossy(),
                        });
                        let Value::Object(map) = record else {
                            return false;
                        };
                        store.append_log(&chat, &map).is_ok()
                    };
                    let target = Target {
                        display: display_path(&final_path, &start),
                        final_path,
                        started: &started,
                        stop: &stop,
                    };
                    let value = Value::Object(args);
                    let file_run = if name == EDIT_FILE {
                        match serde_json::from_value::<edit::EditFileArgs>(value) {
                            Ok(a) => edit::run(&target, &a),
                            Err(e) => {
                                return failure(
                                    &name,
                                    &format!("invalid arguments for {name}: {e}"),
                                    "invalid call",
                                );
                            }
                        }
                    } else {
                        match serde_json::from_value::<write::WriteFileArgs>(value) {
                            Ok(a) => write::run(&target, &a),
                            Err(e) => {
                                return failure(
                                    &name,
                                    &format!("invalid arguments for {name}: {e}"),
                                    "invalid call",
                                );
                            }
                        }
                    };
                    Done {
                        run: file_run.run,
                        log: file_run.log,
                        stored: Map::new(),
                        line: None,
                    }
                })
                .await
            }
            RUN_SHELL => self.run_shell(call, ws, stop, plan.login_off).await,
            _ => None,
        };
        done.unwrap_or_else(|| failure(&fallback, "the tool failed unexpectedly", "failed"))
    }

    /// Runs one command through P2.3 in the chat's start folder, its `started` record stored first (T4, L5, L8), git's login off when Auto says so (A3 G1, G2).
    async fn run_shell(
        &self,
        call: &TurnCall,
        ws: RunWorkspace,
        stop: impl Fn() -> bool + Send + Sync + 'static,
        login_off: bool,
    ) -> Option<Done> {
        let services = Arc::clone(&self.services);
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let call_id = call.call_id.clone();
        let command = call
            .args
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let requested = call.args.get("timeoutSeconds").and_then(Value::as_u64);
        blocking(move || {
            let mut started = Map::new();
            started.insert("type".to_owned(), Value::from("started"));
            started.insert("callId".to_owned(), Value::from(call_id));
            if store.append_log(&chat, &started).is_err() {
                return failure(
                    RUN_SHELL,
                    "svapna could not record the command's start, so it was not run",
                    "could not run",
                );
            }
            let keys = (services.held_keys)();
            let also_hidden = services.values_to_hide(&ws.project_id);
            let held_keys = keys
                .as_deref()
                .map_or(HeldKeys::Unreadable, HeldKeys::Known);
            let request = RunRequest {
                command: &command,
                shell: &services.shell,
                workspace: &ws.root,
                start_folder: &ws.start,
                timeout: Timeout {
                    requested_seconds: requested,
                    default_seconds: services.shell_timeout,
                    max_seconds: services.shell_max_timeout,
                },
                held_keys,
                agent_job: &services.agent_job,
                stop: &stop,
                git_login_off: login_off,
                also_hidden: &also_hidden,
            };
            let ran = shell::run(&request);
            let log = ran.log_fields();
            Done {
                run: ToolRun {
                    ok: ran.ok,
                    model_text: ran.model_text,
                    full_text: ran.log_text,
                    display: ran.display,
                },
                log,
                stored: Map::new(),
                line: None,
            }
        })
        .await
    }
}
