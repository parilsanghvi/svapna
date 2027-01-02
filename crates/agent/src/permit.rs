//! Layer 2 (P2.4 L1 to L5): each call's action is judged by the permission engine right before it runs, with a path resolver backed by P1.4's path code.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use svapna_policy::{
    Action, Context, Decision, Engine, EntryKind, EnvVars, Input, KnownRun, Mode, MountTable,
    PathFacts, ReasonKind, ResolveError, Resolver, ShellKind, Verdict,
};
use svapna_protocol::{ChatMode, PermissionReason, RulesState};
use svapna_winsys::fsinfo;

use crate::rules::RulesView;
use crate::shell::Shell;
use crate::tools::paths::{PathError, follow_path};
use crate::tools::{EDIT_FILE, LIST, READ_FILE, RUN_SHELL, SEARCH, WRITE_FILE};

/// P2.1 I2's facts from the file system, as P1.4 reads them: links checked hop by hop, remote targets never opened (L1).
#[derive(Debug, Clone, Copy, Default)]
pub struct FsResolver;

fn missing(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::NotFound
}

impl Resolver for FsResolver {
    fn facts(&self, path: &str) -> Result<PathFacts, ResolveError> {
        let p = Path::new(path);
        if fsinfo::is_on_remote_drive(p) {
            return Ok(PathFacts {
                kind: EntryKind::File,
                is_link: false,
                final_path: None,
                remote_link: true,
                hard_links: 0,
            });
        }
        let own = match fsinfo::entry_info(p) {
            Ok(info) => info,
            Err(e) if missing(&e) => return Ok(PathFacts::missing()),
            Err(_) => return Err(ResolveError),
        };
        let followed = match follow_path(p) {
            Ok(f) => f,
            Err(PathError::Remote | PathError::Device) => {
                return Ok(PathFacts {
                    kind: EntryKind::File,
                    is_link: own.is_name_surrogate(),
                    final_path: None,
                    remote_link: true,
                    hard_links: 0,
                });
            }
            Err(_) => return Err(ResolveError),
        };
        let opened = fsinfo::open(&followed, false).map_err(|_| ResolveError)?;
        Ok(PathFacts {
            kind: if opened.info.is_directory() {
                EntryKind::Folder
            } else {
                EntryKind::File
            },
            is_link: own.is_name_surrogate(),
            final_path: Some(opened.final_path.to_string_lossy().into_owned()),
            remote_link: false,
            hard_links: opened.info.links,
        })
    }
}

/// The engine's mode for a chat mode (M1, P2.1 T4).
#[must_use]
pub fn mode_of(mode: ChatMode) -> Mode {
    match mode {
        // b7 MD3: what an allow rule covers asks all the same.
        ChatMode::Ask | ChatMode::Plan => Mode::Ask,
        ChatMode::AcceptEdits => Mode::AcceptEdits,
        ChatMode::Auto => Mode::Auto,
    }
}

fn final_or(path: &Path) -> PathBuf {
    fsinfo::final_path(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The folder relative paths start at: the start folder inside the workspace (P2.2 T3, P2.3 X5).
#[must_use]
pub fn start_folder(root: &Path, start: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    for part in start.split('/').filter(|p| !p.is_empty()) {
        path.push(part);
    }
    path
}

/// The engine's context for a chat (L1): its workspace and start folder, svapna home, the user profile, and what P2.3's shell gives the child.
#[must_use]
pub fn context(root: &Path, start: &str, home: &Path, profile: &Path, shell: &Shell) -> Context {
    let workspace = final_or(root);
    let start = final_or(&start_folder(root, start));
    let text = |p: &Path| p.to_string_lossy().into_owned();
    Context {
        workspace: text(&workspace),
        start_folder: Some(text(&start)),
        svapna_home: text(&final_or(home)),
        user_profile: text(&final_or(profile)),
        mounts: shell
            .policy_mounts()
            .unwrap_or_else(|| MountTable::shipped(String::new())),
        env: EnvVars {
            home: shell.env.home.clone(),
            user_profile: shell.env.user_profile.clone(),
        },
    }
}

/// The action a call asks for (P2.1 T3): `None` for a call that is not an action.
#[must_use]
pub fn action_of(name: &str, args: &Map<String, Value>, shell: ShellKind) -> Option<Action> {
    let text = |key: &str| args.get(key).and_then(Value::as_str).map(str::to_owned);
    match name {
        READ_FILE => Some(Action::Read {
            path: text("path")?,
        }),
        LIST | SEARCH => Some(Action::Read {
            path: text("path")
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| ".".to_owned()),
        }),
        EDIT_FILE | WRITE_FILE => Some(Action::Write {
            path: text("path")?,
        }),
        RUN_SHELL => Some(Action::Shell {
            command: text("command")?,
            shell_kind: shell,
        }),
        _ => None,
    }
}

/// Judges one action (L1, L4, R5): an engine failure asks, and while the rules file is unreadable nothing is allowed and nothing offered.
#[must_use]
pub fn judge(
    engine: &Engine,
    action: &Action,
    mode: Mode,
    rules: &RulesView,
    context: &Context,
) -> Verdict {
    judge_with(engine, action, mode, rules, context, None, false).0
}

/// As [`judge`], with A3's scripts predicate; `fault` makes the engine fail as a panic would (SEAM-ENGINE-FAULT). True with the verdict when the engine failed (A1 C2).
#[must_use]
pub fn judge_with(
    engine: &Engine,
    action: &Action,
    mode: Mode,
    rules: &RulesView,
    context: &Context,
    known_run: Option<&dyn KnownRun>,
    fault: bool,
) -> (Verdict, bool) {
    let input = Input {
        action,
        mode,
        rules: &rules.rules,
        context,
        resolver: &FsResolver,
        known_run,
    };
    let evaluated = if fault {
        None
    } else {
        catch_unwind(AssertUnwindSafe(|| engine.evaluate(&input))).ok()
    };
    let failed = evaluated.is_none();
    let mut verdict = evaluated.unwrap_or_else(|| {
        tracing::error!("the permission engine failed; the call asks");
        Verdict {
            decision: Decision::Ask,
            reasons: Vec::new(),
            shell: None,
            offer: None,
            hard_stop: false,
            evidence: Vec::new(),
        }
    });
    if rules.state == RulesState::Unreadable {
        if verdict.decision == Decision::Allow {
            verdict.decision = Decision::Ask;
        }
        verdict.offer = None;
    }
    (verdict, failed)
}

/// The final normalised path a file action was judged on (T6, Q35): the path its reasons name.
#[must_use]
pub fn judged_path(verdict: &Verdict) -> Option<String> {
    verdict.reasons.iter().find_map(|r| r.path.clone())
}

/// Whether a judged path is inside the workspace (P2.1 T1), compared component by component.
#[must_use]
pub fn inside(path: &Path, context: &Context) -> bool {
    let key = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    key(path).starts_with(&key(Path::new(&context.workspace)))
}

/// A reason kind on the wire (A1).
#[must_use]
pub fn wire_reason(kind: ReasonKind) -> PermissionReason {
    match kind {
        ReasonKind::UserDeny => PermissionReason::UserDeny,
        ReasonKind::SecretFile => PermissionReason::SecretFile,
        ReasonKind::SvapnaHome => PermissionReason::SvapnaHome,
        ReasonKind::Token => PermissionReason::Token,
        ReasonKind::GitFolder => PermissionReason::GitFolder,
        ReasonKind::HardLink => PermissionReason::HardLink,
        ReasonKind::RefusedPath => PermissionReason::RefusedPath,
        ReasonKind::AlwaysAsk => PermissionReason::AlwaysAsk,
        ReasonKind::UserAsk => PermissionReason::UserAsk,
        ReasonKind::UserAllow => PermissionReason::UserAllow,
        ReasonKind::InsideWorkspace => PermissionReason::InsideWorkspace,
        ReasonKind::OutsideWorkspace => PermissionReason::OutsideWorkspace,
        ReasonKind::DefaultAsk => PermissionReason::DefaultAsk,
        ReasonKind::AutoJudge => PermissionReason::AutoJudge,
        ReasonKind::AcceptEdits => PermissionReason::AcceptEdits,
        ReasonKind::NotFullyParsed => PermissionReason::NotFullyParsed,
        ReasonKind::Powershell => PermissionReason::Powershell,
        ReasonKind::ScriptChanged => PermissionReason::ScriptChanged,
        ReasonKind::UnpinnedRun => PermissionReason::UnpinnedRun,
    }
}

/// The verdict's reason kinds, each once, in order (A1).
#[must_use]
pub fn reason_kinds(verdict: &Verdict) -> Vec<PermissionReason> {
    let mut out = Vec::new();
    for r in &verdict.reasons {
        let kind = wire_reason(r.kind);
        if !out.contains(&kind) {
            out.push(kind);
        }
    }
    out
}

/// The kinds of the reasons that push toward asking (Q16).
#[must_use]
pub fn ask_kinds(verdict: &Verdict) -> Vec<PermissionReason> {
    let mut out = Vec::new();
    for r in verdict
        .reasons
        .iter()
        .filter(|r| r.decision == Decision::Ask)
    {
        let kind = wire_reason(r.kind);
        if !out.contains(&kind) {
            out.push(kind);
        }
    }
    out
}

fn decision_name(decision: Decision) -> &'static str {
    match decision {
        Decision::Allow => "allow",
        Decision::Judge | Decision::Ask => "ask",
        Decision::Deny => "deny",
    }
}

/// The `log.jsonl` record of a verdict (L3).
#[must_use]
pub fn log_record(task_id: &str, call_id: &str, verdict: &Verdict) -> Value {
    log_record_as(task_id, call_id, verdict.decision, verdict, None)
}

/// As [`log_record`], with the decision the flow reached and A3 U3's `auto` field.
#[must_use]
pub fn log_record_as(
    task_id: &str,
    call_id: &str,
    decision: Decision,
    verdict: &Verdict,
    auto: Option<Value>,
) -> Value {
    let mut rule_ids: Vec<String> = Vec::new();
    for r in &verdict.reasons {
        if let Some(id) = &r.rule_id
            && !rule_ids.contains(id)
        {
            rule_ids.push(id.clone());
        }
    }
    let mut record = json!({
        "type": "permission",
        "taskId": task_id,
        "callId": call_id,
        "decision": decision_name(decision),
        "reasons": reason_kinds(verdict),
        "ruleIds": rule_ids,
        "fullyParsed": verdict.shell.as_ref().map(|s| s.fully_parsed),
    });
    if let (Some(auto), Value::Object(map)) = (auto, &mut record) {
        map.insert("auto".to_owned(), auto);
    }
    record
}

/// The plain words of a deny, by its first deny reason (L2).
#[must_use]
pub fn deny_copy(tool: &str, verdict: &Verdict) -> String {
    let shell = tool == RUN_SHELL;
    let reading = matches!(tool, READ_FILE | LIST | SEARCH);
    let kind = verdict
        .reasons
        .iter()
        .find(|r| r.decision == Decision::Deny)
        .map(|r| r.kind);
    let text = match (kind, shell) {
        (Some(ReasonKind::SecretFile), true) => {
            "svapna doesn't run commands that read secret files such as .env"
        }
        (Some(ReasonKind::SecretFile), false) if reading => {
            "svapna doesn't read secret files such as .env"
        }
        (Some(ReasonKind::SecretFile), false) => "svapna doesn't write secret files such as .env",
        (Some(ReasonKind::UserDeny), true) => "the user's permission rules deny this command",
        (Some(ReasonKind::UserDeny), false) => "the user's permission rules deny this path",
        (Some(ReasonKind::Token), _) => "svapna doesn't let anything touch its own access token",
        (Some(ReasonKind::SvapnaHome), _) => "svapna doesn't read its own data folder",
        (Some(ReasonKind::GitFolder), _) => "svapna doesn't write inside a .git folder",
        (Some(ReasonKind::HardLink), _) => {
            "svapna doesn't read or write files that have more than one hard link"
        }
        (Some(ReasonKind::RefusedPath), _) => {
            "svapna doesn't use network, device or stream paths, links to them, or paths it can't resolve"
        }
        _ => "svapna's permission rules deny this",
    };
    format!("denied: {text}.")
}

/// The result text when the user answers deny (A3).
pub const USER_DENIED: &str = "The user denied this action.";

/// The result text when the target changed while the prompt waited (Q16).
pub const TARGET_CHANGED: &str = "the target changed while waiting for your answer";

/// The result text when the user declines the init offer (N2).
pub const INIT_DECLINED: &str =
    "The user chose not to initialise git here, so this chat can only read.";
