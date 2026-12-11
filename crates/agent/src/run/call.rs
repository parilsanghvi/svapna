//! One tool call of a turn (P1.4 L2, R5, H32; P2.4 L1 to L8, A1 to A4, N1 to N3, T5 to T7): the read-only gate, layer 2, the prompt, then the tool.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value, json};
use svapna_policy::{Action, Context, Decision, EnvVars, MountTable, RuleDraft, Verdict};
use svapna_protocol::{
    ChatEvent, PermissionAnswer, PermissionAnswerResult, ReadOnlyReason, ToolResultOutcome,
};
use svapna_provider::ToolOutcome;
use tokio::sync::oneshot;

use super::{AnswerRequest, Fault, Loop, OpenAsk, RunWorkspace, TurnCall, Writable, blocking};
use crate::permit::{self, INIT_DECLINED, TARGET_CHANGED, USER_DENIED};
use crate::shell::{self, HeldKeys, RunRequest, Timeout};
use crate::tools::files::Target;
use crate::tools::paths::{PathError, Sandbox, is_secret_path};
use crate::tools::{
    self, EDIT_FILE, LIST, READ_FILE, RUN_SHELL, SEARCH, ToolContext, ToolRun, WRITE_FILE, edit,
    write,
};

/// The `log.jsonl` record stored right before P2.2 N3 starts for a yes to the init offer (Q33).
pub const INIT_STARTED: &str = "initStarted";

/// A call's result and the fields its `toolCall` log record adds.
struct Done {
    run: ToolRun,
    log: Map<String, Value>,
}

impl Done {
    fn of(run: ToolRun) -> Self {
        Self {
            run,
            log: Map::new(),
        }
    }
}

/// How a prompt ended.
enum Asked {
    /// Allowed, with the verdict judged again on the answer (A3).
    Run(Verdict),
    /// Not run: the result it gets.
    Fail(ToolRun),
    /// A Stop ended it (A4).
    Stopped,
}

/// How an init offer ended (N2).
enum Init {
    Ready(RunWorkspace),
    Declined,
    Failed(String),
    Stopped,
}

/// The tools a read-only chat never runs (N1).
fn writes(name: &str) -> bool {
    matches!(name, EDIT_FILE | WRITE_FILE | RUN_SHELL)
}

fn failure(name: &str, text: &str, what: &str) -> Done {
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
) -> Result<Sandbox, Done> {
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
            return Err(Done::of(ToolRun::error(
                PathError::NotFound.to_string(),
                format!("{name}: failed"),
            )));
        }
        _ => Sandbox::with_base(&ws.root, &base, home),
    })
}

impl Loop {
    /// Runs one valid call and stores its result (L2, R5, H32); `None` when a Stop ended its prompt (A4).
    pub(super) async fn run_call(&mut self, call: &TurnCall) -> Result<Option<bool>, Fault> {
        let started_at = self.rec.now_rfc3339();
        let started = self.clock.now();
        let Some(done) = self.act(call).await? else {
            return Ok(None);
        };
        let duration_ms =
            u64::try_from(self.clock.now().saturating_sub(started).as_millis()).unwrap_or(u64::MAX);
        let outcome = if done.run.ok {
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
            "fullResult": done.run.full_text,
            "startedAt": started_at,
            "durationMs": duration_ms,
        }) {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        record.extend(done.log);
        self.rec.log(Value::Object(record)).await;
        let model_copy = if done.run.ok {
            ToolOutcome::Ok {
                output: Value::String(done.run.model_text),
            }
        } else {
            ToolOutcome::Error {
                message: done.run.model_text,
            }
        };
        self.rec
            .result(call, outcome, &model_copy, done.run.display)
            .await?;
        Ok(Some(done.run.ok))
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

    /// The gate, the verdict and the prompt, then the tool; `None` when a Stop ended a prompt.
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
        let (verdict, context) = self.judge(call, &action).await;
        let verdict = match verdict.decision {
            Decision::Deny => return Ok(Some(denied(&name, &verdict))),
            Decision::Allow => verdict,
            Decision::Judge | Decision::Ask => {
                match self.ask(call, &action, verdict, &context).await? {
                    Asked::Run(again) => again,
                    Asked::Fail(run) => return Ok(Some(Done::of(run))),
                    Asked::Stopped => return Ok(None),
                }
            }
        };
        let mut done = self.execute(call, &verdict, &context).await;
        if let Some(note) = note {
            done.run.model_text.insert_str(0, &note);
            done.run.full_text.insert_str(0, &note);
        }
        Ok(Some(done))
    }

    /// Layer 2's verdict for the call with the rules and mode current now, logged (L1, L3, L4, M2, R3).
    async fn judge(&self, call: &TurnCall, action: &Action) -> (Verdict, Context) {
        let services = Arc::clone(&self.services);
        let ws = self.workspace.clone();
        let home = self.home.clone();
        let mode = permit::mode_of(self.rec.sink.mode(&self.rec.chat_id));
        let judged_action = action.clone();
        let judged = blocking(move || {
            let context = permit::context(
                &ws.root,
                &ws.start,
                &home,
                &services.profile,
                &services.shell,
            );
            let rules = services.rules.current(&ws.project_id);
            let verdict = permit::judge(&services.engine, &judged_action, mode, &rules, &context);
            (verdict, context)
        })
        .await;
        let (verdict, context) = judged.unwrap_or_else(|| {
            tracing::error!(chat = %self.rec.chat_id, "a call could not be judged; it asks");
            (
                Verdict {
                    decision: Decision::Ask,
                    reasons: Vec::new(),
                    shell: None,
                    offer: None,
                    hard_stop: false,
                    evidence: Vec::new(),
                },
                plain_context(&self.workspace, &self.home),
            )
        });
        self.rec
            .log(permit::log_record(
                &self.rec.task_id,
                &call.call_id,
                &verdict,
            ))
            .await;
        (verdict, context)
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
    async fn wait_answer(&self, rx: oneshot::Receiver<AnswerRequest>) -> Option<AnswerRequest> {
        tokio::select! {
            biased;
            () = self.cancel.cancelled() => None,
            answer = rx => answer.ok(),
        }
    }

    /// Stores the record that ends a prompt, then lets the daemon drop it (A2, A3, A4).
    async fn end_ask(&mut self, event: ChatEvent, ask_id: &str) -> Result<(), Fault> {
        let seq = self.rec.put(event, Map::new()).await?;
        self.rec.sink.close_ask(&self.rec.chat_id, ask_id);
        self.rec
            .sink
            .pending_ask_changed(&self.rec.chat_id, false, seq);
        Ok(())
    }

    /// Opens a prompt and stores its record (A1, A2); `None` when nothing can answer.
    async fn open(
        &mut self,
        event: ChatEvent,
        ask_id: &str,
        always_allow: bool,
    ) -> Result<Option<oneshot::Receiver<AnswerRequest>>, Fault> {
        let Some(rx) = self.rec.sink.open_ask(
            &self.rec.chat_id,
            OpenAsk {
                ask_id: ask_id.to_owned(),
                always_allow,
                offers: Vec::new(),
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

    /// Holds the call as a prompt until the user answers (A1 to A4); allow answers are judged again (A3, Q16 to Q18).
    async fn ask(
        &mut self,
        call: &TurnCall,
        action: &Action,
        verdict: Verdict,
        context: &Context,
    ) -> Result<Asked, Fault> {
        let name = call.name.clone();
        let offer = Self::offer_for(&name, &verdict, context);
        let ask_id = uuid::Uuid::now_v7().to_string();
        let summary = match action {
            Action::Shell { command, .. } => command.clone(),
            Action::Read { path } | Action::Write { path } => {
                permit::judged_path(&verdict).unwrap_or_else(|| path.clone())
            }
        };
        let description = call
            .args
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut offers = vec![PermissionAnswer::AllowOnce];
        if offer.is_some() {
            offers.push(PermissionAnswer::AlwaysAllow);
        }
        offers.push(PermissionAnswer::Deny);
        let event = ChatEvent::PermissionAsked {
            ask_id: ask_id.clone(),
            call_id: call.call_id.clone(),
            tool: name.clone(),
            summary,
            reasons: permit::reason_kinds(&verdict),
            description,
            always_allow: offer.as_ref().map(ToString::to_string),
            offers,
            stop: None,
            scripts: None,
            git_login_off: None,
        };
        let Some(rx) = self.open(event, &ask_id, offer.is_some()).await? else {
            return Ok(Asked::Fail(
                failure(
                    &name,
                    "no one can answer permission prompts here",
                    "not answered",
                )
                .run,
            ));
        };
        let Some(request) = self.wait_answer(rx).await else {
            return self.unanswered(&name, &ask_id).await;
        };
        let answer = request.answer;
        let finish = |rule_saved: Option<bool>| PermissionAnswerResult { rule_saved };
        let always = answer == PermissionAnswer::AlwaysAllow;
        let answered = |rule_id: Option<String>| ChatEvent::PermissionAnswered {
            ask_id: ask_id.clone(),
            answer,
            rule_id,
            action_key: None,
            pins: None,
        };
        if answer == PermissionAnswer::Deny {
            self.end_ask(answered(None), &ask_id).await?;
            let _ = request.reply.send(finish(None));
            return Ok(Asked::Fail(failure(&name, USER_DENIED, "denied").run));
        }
        let (again, context) = self.judge(call, action).await;
        let not_saved = always.then_some(false);
        if again.decision == Decision::Deny {
            self.end_ask(answered(None), &ask_id).await?;
            let _ = request.reply.send(finish(not_saved));
            return Ok(Asked::Fail(denied(&name, &again).run));
        }
        let file_action = !matches!(action, Action::Shell { .. });
        let shown = permit::reason_kinds(&verdict);
        let moved = file_action && permit::judged_path(&verdict) != permit::judged_path(&again);
        let new_ask = permit::ask_kinds(&again).iter().any(|k| !shown.contains(k));
        if moved || new_ask {
            self.end_ask(answered(None), &ask_id).await?;
            let _ = request.reply.send(finish(not_saved));
            return Ok(Asked::Fail(failure(&name, TARGET_CHANGED, "not run").run));
        }
        let mut rule_id = None;
        if always
            && let (Some(shown_offer), Some(now_offer)) =
                (&offer, Self::offer_for(&name, &again, &context))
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
        let rule_saved = always.then_some(rule_id.is_some());
        self.end_ask(answered(rule_id), &ask_id).await?;
        let _ = request.reply.send(finish(rule_saved));
        Ok(Asked::Run(again))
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
        let Some(rx) = self.open(event, &ask_id, false).await? else {
            return Ok(Init::Failed(
                "no one can answer the offer to initialise git here".to_owned(),
            ));
        };
        let Some(request) = self.wait_answer(rx).await else {
            return Ok(match self.unanswered(&call.name, &ask_id).await? {
                Asked::Stopped => Init::Stopped,
                _ => Init::Failed("the offer to initialise git ended without an answer".to_owned()),
            });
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
    fn stop_check(&self) -> impl Fn() -> bool + Send + Sync + 'static {
        let cancel = Arc::clone(&self.cancel);
        let hook = self.tool_hook.clone();
        move || {
            if let Some(hook) = &hook {
                hook();
            }
            cancel.is_cancelled()
        }
    }

    /// Runs the call's tool on what was judged (T5, T6).
    async fn execute(&self, call: &TurnCall, verdict: &Verdict, context: &Context) -> Done {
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
                        Err(done) => return done,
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
                    }
                })
                .await
            }
            RUN_SHELL => self.run_shell(call, ws, stop).await,
            _ => None,
        };
        done.unwrap_or_else(|| failure(&fallback, "the tool failed unexpectedly", "failed"))
    }

    /// Runs one command through P2.3 in the chat's start folder, its `started` record stored first (T4, L5, L8).
    async fn run_shell(
        &self,
        call: &TurnCall,
        ws: RunWorkspace,
        stop: impl Fn() -> bool + Send + Sync + 'static,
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
                git_login_off: false,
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
            }
        })
        .await
    }
}
