//! The stops before a project check starts (O3 U): a script Auto doesn't know, and a command denied or blocked in the task.

use std::sync::Arc;

use svapna_policy::{
    Action, KnownRun, Mode, ParseCause, ParseIssue, PathProblem, ReasonKind, RuleSet, ShellReport,
    Verdict, names_interpreter, reads_as_option,
};
use svapna_protocol::{
    AutoDegraded, ChatEvent, ChatMode, GateLayerKind, PermissionAnswer, PermissionAnswerResult,
    PermissionReason, ProjectCheck, PromptGateCheck, PromptStop, RulesState, ScriptPin, ScriptView,
    Unheld,
};

use super::call::pins_shown;
use super::{Fault, Loop, TurnCall, blocking};
use crate::auto::scripts::{self, Hasher, Predicate, RunFile};
use crate::auto::{self, EngineCall};
use crate::cancel::CancelToken;
use crate::gate::{self, StartFault};
use crate::permit;
use crate::rules::RulesView;
use crate::shell;
use crate::tools::RUN_SHELL;
use crate::workspace::scripts::ScriptGit;

/// What the stops leave a check to do.
pub(super) enum Cleared {
    /// Start it, its run files held and git's login off as U5 says.
    Run { held: Vec<RunFile>, login_off: bool },
    /// U4: the user denied it.
    Denied,
    /// C6: it fails without starting.
    CouldNotStart(StartFault),
    /// Stopped or cancelled at its prompt (R1, M2).
    Stopped,
}

/// What the engine refused, could not follow or did not report (U2).
#[derive(Debug, PartialEq, Eq)]
enum Untraced {
    NoReport,
    Refused(Option<String>),
    Issue(ParseIssue),
}

impl Untraced {
    /// The path to show as a link, when it is one.
    fn link(&self) -> Option<&str> {
        match self {
            Self::Refused(path) => path.as_deref(),
            Self::Issue(issue) => issue.detail.as_deref().filter(|_| {
                matches!(
                    issue.path_problem,
                    Some(PathProblem::RemoteLink | PathProblem::LinkBeforeDotDot)
                )
            }),
            Self::NoReport => None,
        }
    }
}

/// A check's command as the engine reports it; no verdict, rule or decision is taken from it (Q8).
struct Look {
    action: Action,
    report: Verdict,
    workspace: String,
    key: String,
    files: Vec<RunFile>,
    unknown: Vec<String>,
    untraced: Vec<Untraced>,
    /// The engine failed, so what it runs can't be told.
    failed: bool,
}

/// Every file the report says the command runs (A1 S2c); `runs_file` adds one only where an unparsed command leaves `run_files` empty, and never an interpreter outside the workspace.
fn run_files(report: &Verdict, workspace: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(shell) = &report.shell else {
        return out;
    };
    for command in &shell.commands {
        let direct = command.runs_file.iter().filter(|f| {
            !shell.fully_parsed
                && (scripts::relative(f, workspace).is_some() || !names_interpreter(f))
        });
        for file in command.run_files.iter().chain(direct) {
            if !out.iter().any(|f| f.eq_ignore_ascii_case(file)) {
                out.push(file.clone());
            }
        }
    }
    out
}

/// Characters no file name can hold, separators and the drive colon aside.
const NOT_IN_A_NAME: [char; 6] = ['*', '?', '|', '<', '>', '"'];

/// Whether `word` may be an interpreter's script: its first word, or one its options may leave to be; `deno` and `bun` take theirs after `run`.
fn is_script_word(shell: &ShellReport, word: &str) -> bool {
    shell.commands.iter().any(|c| {
        c.words.iter().enumerate().any(|(i, w)| {
            (w == "run" || names_interpreter(w))
                && scripts_after(w, &c.words[i + 1..]).any(|w| w == word)
        })
    })
}

/// The words before the arguments: a word after an option may be its value, so the next may be the script too, but none is after a module or inline code.
fn scripts_after<'a>(
    interpreter: &'a str,
    words: &'a [String],
) -> impl Iterator<Item = &'a String> {
    let is_option = |w: &str| reads_as_option(interpreter, w);
    let mut before = "";
    let mut done = false;
    words.iter().filter(move |w| {
        let option = is_option(w);
        let taken = !done && !option;
        done |= taken && (!is_option(before) || matches!(before, "-m" | "-c" | "+c"));
        before = w.as_str();
        taken
    })
}

fn untraced(report: &Verdict) -> Vec<Untraced> {
    let refused = report
        .reasons
        .iter()
        .filter(|r| r.kind == ReasonKind::RefusedPath)
        .map(|r| Untraced::Refused(r.path.clone()));
    let Some(shell) = &report.shell else {
        return std::iter::once(Untraced::NoReport).chain(refused).collect();
    };
    let issues = shell.issues.iter().filter(|i| match i.path_problem {
        Some(PathProblem::ResolverError)
            if i.cause == ParseCause::UnresolvablePath
                && i.detail
                    .as_deref()
                    .is_some_and(|d| d.contains(NOT_IN_A_NAME) && !is_script_word(shell, d)) =>
        {
            false
        }
        Some(
            PathProblem::RemoteLink | PathProblem::LinkBeforeDotDot | PathProblem::ResolverError,
        ) => true,
        Some(_) => i.cause == ParseCause::Interpreter,
        None => false,
    });
    refused
        .chain(issues.cloned().map(Untraced::Issue))
        .collect()
}

fn same_set(a: &[Untraced], b: &[Untraced]) -> bool {
    a.iter().all(|u| b.contains(u)) && b.iter().all(|u| a.contains(u))
}

impl Loop {
    /// The engine's report on a check's command from its own folder, its run files held and checked when `hold` (U2), and its action key (U3).
    async fn look(&self, check: &ProjectCheck, hold: bool) -> Result<Look, Fault> {
        let services = Arc::clone(&self.services);
        let root = self.workspace.root.clone();
        let home = self.home.clone();
        let store = Arc::clone(&self.rec.store);
        let chat = self.rec.chat_id.clone();
        let pins = self.rec.history.auto().pins.clone();
        let folder = gate::folder_rel(&check.folder);
        let action = Action::Shell {
            command: check.command.clone(),
            shell_kind: services.shell.kind,
        };
        blocking(move || {
            let seams = &services.auto.seams;
            let context =
                permit::context(&root, &folder, &home, &services.profile, &services.shell);
            let rules = RulesView {
                state: RulesState::Ok,
                rules: RuleSet::new(Vec::new()),
            };
            let fault = seams.engine_fault.as_ref().is_some_and(|f| f(&action));
            let git = if hold {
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
            let (report, failed) = permit::judge_with(
                &services.engine,
                &action,
                Mode::Auto,
                &rules,
                &context,
                hold.then_some(&predicate as &dyn KnownRun),
                fault,
            );
            let unknown = if hold {
                let mut files = run_files(&report, &context.workspace);
                files.retain(|f| !predicate.known(f));
                files
            } else {
                Vec::new()
            };
            if let Some(log) = &seams.engine_log {
                log(EngineCall {
                    mode: Mode::Auto,
                    known_run: hold,
                    verdict: report.clone(),
                });
            }
            let untraced = if hold && !failed {
                untraced(&report)
            } else {
                Vec::new()
            };
            let key = auto::action_key(&auto::judge_action(RUN_SHELL, &action, &report, &context));
            Look {
                action,
                report,
                workspace: context.workspace,
                key,
                files: predicate.into_files(),
                unknown,
                untraced,
                failed,
            }
        })
        .await
        .ok_or(Fault)
    }

    /// The stop a check meets: the task's own first, then an unknown script or a failed engine (U2, U3, A3 F1).
    fn stop_of(&self, look: &Look, hold: bool) -> Option<PromptStop> {
        let book = self.rec.history.auto();
        if book.denied(&look.key) {
            Some(PromptStop::DeniedInTask {})
        } else if book.sticky(&look.key).is_some() {
            Some(PromptStop::BlockedInTask {})
        } else if !look.unknown.is_empty()
            || !look.untraced.is_empty()
            || (look.failed && (hold || book.holds_any()))
        {
            Some(PromptStop::Structural {
                reasons: unpinned(look),
            })
        } else {
            None
        }
    }

    /// C3, then U2 to U5 for one check, with one prompt at most; `cancel` is the gate's own (M2).
    pub(super) async fn clear_check(
        &mut self,
        call: &TurnCall,
        layer: GateLayerKind,
        check: &ProjectCheck,
        cancel: &CancelToken,
    ) -> Result<Cleared, Fault> {
        let root = self.workspace.root.clone();
        let folder = gate::folder_rel(&check.folder);
        let usable = {
            let folder = folder.clone();
            blocking(move || gate::folder_usable(&root, &folder))
                .await
                .ok_or(Fault)?
        };
        if !usable {
            return Ok(Cleared::CouldNotStart(gate::folder_fault(&folder)));
        }
        let in_auto = self.rec.sink.mode(&self.rec.chat_id) == ChatMode::Auto;
        let hold = in_auto
            && self
                .degraded()
                .await
                .iter()
                .all(|c| *c == AutoDegraded::Elevated);
        let look = self.look(check, hold).await?;
        let Some(stop) = self.stop_of(&look, hold) else {
            return Ok(Cleared::Run {
                held: look.files,
                login_off: in_auto,
            });
        };
        self.ask_check(call, layer, check, cancel, (look, stop), (hold, in_auto))
            .await
    }

    /// The gate's prompt (U2 to U4, P5), and A3 P5's re-check of an allow before it pins or lifts anything (Z21).
    async fn ask_check(
        &mut self,
        call: &TurnCall,
        layer: GateLayerKind,
        check: &ProjectCheck,
        cancel: &CancelToken,
        (look, stop): (Look, PromptStop),
        (hold, in_auto): (bool, bool),
    ) -> Result<Cleared, Fault> {
        let Some(summary) = self.redacted(&check.command).await? else {
            return Ok(Cleared::CouldNotStart(StartFault::Keys));
        };
        let ask_id = uuid::Uuid::now_v7().to_string();
        let reasons = unpinned(&look);
        let git = in_auto && auto::git_named(&look.action, &look.report);
        let (key, failed) = (look.key, look.failed);
        let untraced = look.untraced;
        let (mut views, shown) = self
            .script_views(look.unknown, look.files, look.workspace)
            .await;
        for path in untraced.iter().filter_map(Untraced::link) {
            if !views.iter().any(|v| v.path == path) {
                views.push(ScriptView {
                    path: path.to_owned(),
                    unheld: Some(Unheld::Link),
                    ..ScriptView::default()
                });
            }
        }
        let offers = vec![PermissionAnswer::AllowOnce, PermissionAnswer::Deny];
        let event = ChatEvent::PermissionAsked {
            ask_id: ask_id.clone(),
            call_id: call.call_id.clone(),
            tool: RUN_SHELL.to_owned(),
            summary,
            reasons,
            description: None,
            always_allow: None,
            offers: offers.clone(),
            stop: Some(stop),
            scripts: (!views.is_empty()).then_some(views),
            git_login_off: git.then_some(true),
            gate_check: Some(PromptGateCheck {
                layer,
                name: check.name.clone(),
            }),
            outside: None,
        };
        let Some(rx) = self.open(event, &ask_id, offers).await? else {
            return Ok(Cleared::Stopped);
        };
        let request = tokio::select! {
            biased;
            () = self.cancel.cancelled() => None,
            () = cancel.cancelled() => None,
            answer = rx => answer.ok(),
        };
        let Some(request) = request else {
            self.end_ask(
                ChatEvent::PermissionCancelled {
                    ask_id: ask_id.clone(),
                },
                &ask_id,
            )
            .await?;
            return Ok(Cleared::Stopped);
        };
        let answer = request.answer;
        let answered =
            |action_key: Option<String>, pins: Vec<ScriptPin>| ChatEvent::PermissionAnswered {
                ask_id: ask_id.clone(),
                answer,
                rule_id: None,
                action_key,
                pins: (!pins.is_empty()).then_some(pins),
            };
        let reply = PermissionAnswerResult { rule_saved: None };
        if answer == PermissionAnswer::Deny {
            self.end_ask(answered(Some(key), Vec::new()), &ask_id)
                .await?;
            let _ = request.reply.send(reply);
            return Ok(Cleared::Denied);
        }
        let mut again = self.look(check, hold).await?;
        let same = again.key == key
            && again.failed == failed
            && same_set(&again.untraced, &untraced)
            && self
                .recheck(&shown, &again.unknown, &mut again.files, again.workspace)
                .await;
        if !same {
            // Z21: with no key stored, the answer lifts nothing.
            self.end_ask(answered(None, Vec::new()), &ask_id).await?;
            let _ = request.reply.send(reply);
            return Ok(Cleared::CouldNotStart(StartFault::TargetChanged));
        }
        let pins = pins_shown(&shown, &again.files);
        self.end_ask(answered(Some(key), pins), &ask_id).await?;
        let _ = request.reply.send(reply);
        if let Some(gate) = &self.services.auto.seams.before_run {
            gate();
        }
        Ok(Cleared::Run {
            held: again.files,
            login_off: in_auto || self.rec.sink.mode(&self.rec.chat_id) == ChatMode::Auto,
        })
    }

    /// N12: the command after P2.3 O4's redaction; `None` when the held keys can't be read.
    async fn redacted(&self, command: &str) -> Result<Option<String>, Fault> {
        let services = Arc::clone(&self.services);
        let command = command.to_owned();
        blocking(move || (services.held_keys)().map(|keys| shell::redact_command(&keys, &command)))
            .await
            .ok_or(Fault)
    }
}

fn unpinned(look: &Look) -> Vec<PermissionReason> {
    if look.unknown.is_empty() && look.untraced.is_empty() {
        Vec::new()
    } else {
        vec![PermissionReason::UnpinnedRun]
    }
}
