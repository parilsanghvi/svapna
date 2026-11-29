//! Where everything lives under svapna home (the layout table, D). Every
//! function takes a validated id or provider (D4), so no path is built from
//! an unchecked string.

use std::path::{Path, PathBuf};

use crate::ids::{ChatId, ProjectId, Provider};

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

/// `chats\<chatId>\deleted.json`: when a chat whose task records are kept
/// was deleted (S41).
#[must_use]
pub fn deleted_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(DELETED_FILE)
}

/// `chats\<chatId>\queue.json`: messages queued mid-answer (P1.6 Q2).
#[must_use]
pub fn queue_path(root: &Path, chat: &ChatId) -> PathBuf {
    chat_dir(root, chat).join(QUEUE_FILE)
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

/// `projects\folders.json`, the remembered answers to asks (S25).
#[must_use]
pub fn folders_path(root: &Path) -> PathBuf {
    projects_dir(root).join(FOLDERS_FILE)
}

/// `config.toml`.
#[must_use]
pub fn config_path(root: &Path) -> PathBuf {
    root.join("config.toml")
}

pub(crate) const MESSAGES_FILE: &str = "messages.jsonl";
pub(crate) const TASKS_FILE: &str = "tasks.jsonl";
pub(crate) const LOG_FILE: &str = "log.jsonl";
pub(crate) const META_FILE: &str = "meta.json";
pub(crate) const FOLDERS_FILE: &str = "folders.json";
pub(crate) const DELETED_FILE: &str = "deleted.json";
pub(crate) const QUEUE_FILE: &str = "queue.json";
