//! Where everything lives under svapna home (D); paths are built only from validated ids (D4).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::clock::{parse_rfc3339, rfc3339_utc};
use crate::ids::{ChatId, ProjectId, Provider, RunId};

/// `chats\`.
#[must_use]
pub fn chats_dir(root: &Path) -> PathBuf {
    root.join("chats")
}

/// `chats\<chatId>\`.
#[must_use]
pub fn chat_dir(root: &Path, chat: &ChatId) -> PathBuf {
    chats_dir(root).join(chat.as_str())
}

/// `chats\<chatId>\messages.jsonl`.
#[must_use]
pub fn messages_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(MESSAGES_FILE)
}

/// `chats\<chatId>\tasks.jsonl`.
#[must_use]
pub fn tasks_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(TASKS_FILE)
}

/// `chats\<chatId>\log.jsonl`.
#[must_use]
pub fn log_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(LOG_FILE)
}

/// `chats\<chatId>\meta.json`.
#[must_use]
pub fn meta_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(META_FILE)
}

/// `chats\<chatId>\deleted.json` (S41).
#[must_use]
pub fn deleted_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(DELETED_FILE)
}

/// `chats\<chatId>\pictures\`: the pictures of its messages (b8 ST1).
#[must_use]
pub fn pictures_dir(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(PICTURES_DIR)
}

/// `chats\<chatId>\queue.json`: messages queued mid-answer (P1.6 Q2).
#[must_use]
pub fn queue_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(QUEUE_FILE)
}

/// `chats\<chatId>\workspace.json`: the chat's clone or read-only reason (P2.2 B1).
#[must_use]
pub fn workspace_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(WORKSPACE_FILE)
}

/// `chats\<chatId>\workspace.index`: svapna's own index for the chat's clone, outside it (P2.2 G9).
#[must_use]
pub fn workspace_index_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(WORKSPACE_INDEX_FILE)
}

/// `workspaces\`: what svapna keeps about clones beyond one chat (P2.2 X3).
#[must_use]
pub fn workspaces_dir(root: &Path) -> PathBuf {
    root.join("workspaces")
}

/// `workspaces\pending-delete.json`: clone folders to delete at the next daemon start (P2.2 X3, Y9).
#[must_use]
pub fn pending_delete_path(root: &Path) -> PathBuf {
    workspaces_dir(root).join("pending-delete.json")
}

/// `workspaces\no-hooks\`: the empty folder `core.hooksPath` names in every harness call in a clone (P2.2 G3).
#[must_use]
pub fn no_hooks_dir(root: &Path) -> PathBuf {
    workspaces_dir(root).join("no-hooks")
}

/// `workspaces\tmp\`: short-lived inputs for harness git calls, emptied at daemon start.
#[must_use]
pub fn workspaces_tmp_dir(root: &Path) -> PathBuf {
    workspaces_dir(root).join("tmp")
}

/// `workspaces\backups\`: the checkout files svapna saved before bringing work back, kept 30 days (P2.8 G2, W4).
#[must_use]
pub fn backups_dir(root: &Path) -> PathBuf {
    workspaces_dir(root).join("backups")
}

/// `workspaces\empty\`: the empty folder guarded git reads of a checkout run in (M1 G8).
#[must_use]
pub fn git_empty_dir(root: &Path) -> PathBuf {
    workspaces_dir(root).join("empty")
}

/// `memory.git\`: the memory repo, bare (M1 L1).
#[must_use]
pub fn memory_git_dir(root: &Path) -> PathBuf {
    root.join("memory.git")
}

/// `memory.state.json`: the memory commit svapna last wrote or the user acknowledged (M1 L1, S1).
#[must_use]
pub fn memory_state_path(root: &Path) -> PathBuf {
    root.join("memory.state.json")
}

/// `models.state.json`: the models kept from before chats had their own (Claude C3 M2, J7).
#[must_use]
pub fn model_state_path(root: &Path) -> PathBuf {
    root.join("models.state.json")
}

/// `memory-tmp\`: temporary folders for memory's git calls, and their working folder (M1 L1, G4).
#[must_use]
pub fn memory_tmp_dir(root: &Path) -> PathBuf {
    root.join("memory-tmp")
}

/// `memory.git.init-<random>\`: the memory repo while a first start builds it (M1 L1, K4).
#[must_use]
pub fn memory_init_dir(root: &Path, random: u64) -> PathBuf {
    root.join(format!("memory.git.init-{random:016x}"))
}

/// `memory.broken-<YYYYMMDDTHHMMSSZ>\`: damaged memory the user set aside at `at`; a repeat adds `-2`, `-3` and so on (M1 L1, B3).
#[must_use]
pub fn memory_broken_dir(root: &Path, at: SystemTime, repeat: u32) -> PathBuf {
    set_aside_dir(root, "memory", at, repeat)
}

/// `dreams\`: what dreams remember between nights (V2.5 D1 F1).
#[must_use]
pub fn dreams_dir(root: &Path) -> PathBuf {
    root.join("dreams")
}

/// `dreams\runs\`.
#[must_use]
pub fn dream_runs_dir(root: &Path) -> PathBuf {
    dreams_dir(root).join("runs")
}

/// `dreams\runs\<runId>\`.
#[must_use]
pub fn dream_run_dir(root: &Path, run: &RunId) -> PathBuf {
    dream_runs_dir(root).join(run.as_str())
}

/// `dreams\candidates\`: one file for each scope (V2.5 D1 N1).
#[must_use]
pub fn dream_candidates_dir(root: &Path) -> PathBuf {
    dreams_dir(root).join("candidates")
}

/// `dreams\pending\`: one file for each scope (V2.5 D1 N1).
#[must_use]
pub fn dream_pending_dir(root: &Path) -> PathBuf {
    dreams_dir(root).join("pending")
}

/// `dreams.broken-<YYYYMMDDTHHMMSSZ>\`: dream state the user set aside at `at`; a repeat adds `-2`, `-3` and so on (V2.5 D1 SF2).
#[must_use]
pub fn dreams_broken_dir(root: &Path, at: SystemTime, repeat: u32) -> PathBuf {
    set_aside_dir(root, "dreams", at, repeat)
}

fn set_aside_dir(root: &Path, what: &str, at: SystemTime, repeat: u32) -> PathBuf {
    let time = compact_time(at);
    let suffix = if repeat < 2 {
        String::new()
    } else {
        format!("-{repeat}")
    };
    root.join(format!("{what}.broken-{time}{suffix}"))
}

/// `at` in UTC as `YYYYMMDDTHHMMSSZ`.
#[must_use]
pub fn compact_time(at: SystemTime) -> String {
    let time = rfc3339_utc(at);
    let time = time.split('.').next().unwrap_or(&time);
    format!("{}Z", time.replace(['-', ':'], ""))
}

/// The time [`compact_time`] wrote as `text`.
#[must_use]
pub fn parse_compact_time(text: &str) -> Option<SystemTime> {
    let part = |from: usize, to: usize| text.get(from..to);
    let (year, month, day) = (part(0, 4)?, part(4, 6)?, part(6, 8)?);
    let (hour, minute, second) = (part(9, 11)?, part(11, 13)?, part(13, 15)?);
    let at = parse_rfc3339(&format!("{year}-{month}-{day}T{hour}:{minute}:{second}Z"))?;
    (compact_time(at) == text).then_some(at)
}

/// `usage\`.
#[must_use]
pub fn usage_dir(root: &Path) -> PathBuf {
    root.join("usage")
}

/// `usage\<provider>.json`, the running totals.
#[must_use]
pub fn usage_totals_path(root: &Path, provider: Provider) -> PathBuf {
    usage_dir(root).join(format!("{}.json", provider.as_str()))
}

/// `usage\meter\`.
#[must_use]
pub fn meter_dir(root: &Path) -> PathBuf {
    usage_dir(root).join("meter")
}

/// `usage\meter\<YYYY-MM>.jsonl` for a UTC month string `YYYY-MM`.
#[must_use]
pub(crate) fn meter_path(root: &Path, month: &str) -> PathBuf {
    meter_dir(root).join(format!("{month}.jsonl"))
}

/// `projects\`.
#[must_use]
pub fn projects_dir(root: &Path) -> PathBuf {
    root.join("projects")
}

/// `projects\<projectId>.json`.
#[must_use]
pub fn project_path(root: &Path, project: &ProjectId) -> PathBuf {
    projects_dir(root).join(format!("{}.json", project.as_str()))
}

/// `projects\<projectId>.config.toml`: the project's settings (O1 C1).
#[must_use]
pub fn project_config_path(root: &Path, project: &ProjectId) -> PathBuf {
    projects_dir(root).join(format!("{}.config.toml", project.as_str()))
}

/// `projects\<projectId>.config.state.json`: the config as svapna last wrote it or the user acknowledged it (O1 H2).
#[must_use]
pub fn project_config_state_path(root: &Path, project: &ProjectId) -> PathBuf {
    projects_dir(root).join(format!("{}{CONFIG_STATE_SUFFIX}", project.as_str()))
}

/// `projects\<projectId>.preferences.json`: the project's preferences box (V2.5 D9 M2).
#[must_use]
pub fn project_preferences_path(root: &Path, project: &ProjectId) -> PathBuf {
    projects_dir(root).join(format!("{}{PREFERENCES_SUFFIX}", project.as_str()))
}

/// `projects\folders.json`, the remembered answers to asks (S25).
#[must_use]
pub fn folders_path(root: &Path) -> PathBuf {
    projects_dir(root).join(FOLDERS_FILE)
}

/// `rules\`: each project's permission rules (P2.4 R1).
#[must_use]
pub fn rules_dir(root: &Path) -> PathBuf {
    root.join("rules")
}

/// `rules\<projectId>.toml`: a project's user rules (P2.4 R1, R2).
#[must_use]
pub fn rules_path(root: &Path, project: &ProjectId) -> PathBuf {
    rules_dir(root).join(format!("{}.toml", project.as_str()))
}

/// `rules\<projectId>.state.json`: the hash of the rules file svapna last wrote or the user acknowledged (P2.4 R6).
#[must_use]
pub fn rules_state_path(root: &Path, project: &ProjectId) -> PathBuf {
    rules_dir(root).join(format!("{}.state.json", project.as_str()))
}

/// `tools-approved\<projectId>\`: the tools of outside servers as the user approved them, a file per rule (V2.6 MCP4 M5).
#[must_use]
pub fn approved_tools_dir(root: &Path, project: &ProjectId) -> PathBuf {
    root.join("tools-approved").join(project.as_str())
}

/// `tool-servers.toml`: the outside tool servers the user added, for all projects (V2.6 MCP1 W2).
#[must_use]
pub fn tool_servers_path(root: &Path) -> PathBuf {
    root.join("tool-servers.toml")
}

/// `tool-servers.state.json`: the list of tool servers svapna last wrote or the user accepted (V2.6 MCP1 R1).
#[must_use]
pub fn tool_servers_record_path(root: &Path) -> PathBuf {
    root.join("tool-servers.state.json")
}

/// `tool-lists\`: what each tool server said it can do (V2.6 MCP2 L4).
#[must_use]
pub fn tool_lists_dir(root: &Path) -> PathBuf {
    root.join("tool-lists")
}

/// `tool-lists\<list>.json`: a service's id, or a program's with its project.
#[must_use]
pub fn tool_list_path(root: &Path, list: &str) -> PathBuf {
    tool_lists_dir(root).join(format!("{list}.json"))
}

/// `auto\`: each project's Auto notice acknowledgement (A3 M4).
#[must_use]
pub fn auto_dir(root: &Path) -> PathBuf {
    root.join("auto")
}

/// `auto\<projectId>.json` (A3 M4).
#[must_use]
pub fn auto_notice_path(root: &Path, project: &ProjectId) -> PathBuf {
    auto_dir(root).join(format!("{}.json", project.as_str()))
}

/// `chats\<chatId>\scripts\`: the chat's kept script copies (A3 S7).
#[must_use]
pub fn chat_scripts_dir(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join("scripts")
}

/// `config.toml`.
#[must_use]
pub fn config_path(root: &Path) -> PathBuf {
    root.join("config.toml")
}

/// `memory.git\config`, byte for byte (M1 L4).
pub const MEMORY_CONFIG: &str = "[core]\n\trepositoryformatversion = 1\n\tbare = true\n\tfilemode = false\n\tsymlinks = false\n\tignorecase = false\n\tlogallrefupdates = false\n\tfsmonitor = false\n\thooksPath = NUL\n[extensions]\n\tobjectformat = sha256\n[gc]\n\tauto = 0\n[maintenance]\n\tauto = false\n";

/// `memory.git\HEAD`, byte for byte (M1 G5 check 4).
pub const MEMORY_HEAD: &str = "ref: refs/heads/live\n";

pub(crate) const MESSAGES_FILE: &str = "messages.jsonl";
pub(crate) const TASKS_FILE: &str = "tasks.jsonl";
pub(crate) const LOG_FILE: &str = "log.jsonl";
pub(crate) const META_FILE: &str = "meta.json";
pub(crate) const CONFIG_STATE_SUFFIX: &str = ".config.state.json";

/// How the name of a project's preferences box ends (V2.5 D9 M2).
pub const PREFERENCES_SUFFIX: &str = ".preferences.json";
pub(crate) const FOLDERS_FILE: &str = "folders.json";
pub(crate) const DELETED_FILE: &str = "deleted.json";
pub(crate) const QUEUE_FILE: &str = "queue.json";
pub(crate) const PICTURES_DIR: &str = "pictures";
pub(crate) const WORKSPACE_FILE: &str = "workspace.json";
pub(crate) const WORKSPACE_INDEX_FILE: &str = "workspace.index";
