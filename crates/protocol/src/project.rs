//! Project identity and config warnings on the wire (P1.2 S1, S14, S28, S33, S37).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::tool_servers::ToolServerProblem;

/// Params of `project.resolve` (S1): the folder the user picked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectResolveParams {
    /// The picked folder, as an absolute path.
    pub folder: String,
}

/// Why a folder is path-keyed although it may be in a repo (S28, S39).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FolderGitState {
    /// No git binary was found.
    GitMissing,
    /// git refused the folder (dubious ownership), failed, or timed out.
    GitRefused,
    /// Its git data leads somewhere svapna doesn't follow.
    NotLocal,
}

/// Result of `project.resolve` (S1, S17, S28): `projectId` or `askId`, plus `state` if git failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectResolveResult {
    /// The project the folder resolved to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// The pending ask that must be answered first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_id: Option<String>,
    /// Set when git was missing or refused the folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<FolderGitState>,
}

/// One candidate project of an ask (S1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectCandidate {
    /// The candidate's project id.
    pub project_id: String,
    /// Where svapna last saw it, for display.
    pub last_known_path: String,
}

/// Params of the `project.ask` notification (P3, S1): one candidate's project, or `"new"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectAskParams {
    /// The ask, answered with `project.answer`.
    pub ask_id: String,
    /// The folder as picked.
    pub folder: String,
    /// The candidate projects.
    pub candidates: Vec<ProjectCandidate>,
}

/// Params of `project.answer` (S1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectAnswerParams {
    /// The ask being answered.
    pub ask_id: String,
    /// A candidate's project id, or `"new"` for a new project.
    pub choice: String,
}

/// The `choice` of [`ProjectAnswerParams`] that makes a new project.
pub const ANSWER_NEW_PROJECT: &str = "new";

/// Result of `project.answer` (S1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectAnswerResult {
    /// The project the folder now resolves to.
    pub project_id: String,
}

/// Why git was refused, when svapna knows (S33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ProjectWarningReason {
    /// A git call hit its 10-second timeout.
    Timeout,
}

/// Params of the `project.warning` notification (S28, S33).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectWarningParams {
    /// The folder as picked.
    pub folder: String,
    /// `gitMissing`, `gitRefused` or `notLocal`.
    pub state: FolderGitState,
    /// Why, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<ProjectWarningReason>,
}

/// Params of `daemon.configWarning` (C3, S14), sent after each handshake while warnings exist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConfigWarningParams {
    /// The config keys whose values fell back to a default or were clamped.
    pub keys: Vec<String>,
    /// True when `config.toml` could not be read at all, so every default applies (S12).
    pub unreadable: bool,
}

/// The `data.reason` of a -32602 to `project.resolve`, `project.answer` or a chat method (S37).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum InvalidParamsReason {
    /// The picked folder does not exist.
    FolderNotFound,
    /// The picked path is not a folder.
    NotAFolder,
    /// No pending ask has that id.
    UnknownAsk,
    /// The choice is neither a candidate's project id nor `"new"`.
    InvalidChoice,
    /// `chat.create`: the folder has a pending project ask; `data.askId` names it (P1.4 M1).
    ProjectAskPending,
    /// No chat has that id (P1.4 M2, M3).
    UnknownChat,
    /// The message is not a valid list of spans (P1.4 M2, P1.2 R7, S23).
    InvalidMessage,
    /// The chat's loop is running (P1.4 M2).
    ChatBusy,
    /// `chat.cancel`: the chat is neither running nor queued (P1.5 S1).
    NotRunning,
    /// `chat.subscribe`: `afterSeq` is above the chat's last seq, given in `data.lastSeq` (P1.5 P3).
    SeqAhead,
    /// `chat.resume`: the chat has no restart-interrupted task waiting for the user (P1.5 R3).
    NotResumable,
    /// `chat.resume`: the chat's model may not go on after what Claude declined; a new message may (Claude C3 D5).
    Declined,
    /// `chat.send` after a `replace` shutdown was accepted (P1.5 T2).
    ShuttingDown,
    /// `chat.unqueue`: no pending or returned entry has that id (P1.6 Q1).
    NotQueued,
    /// `chat.toolResult`: the seq is not a `toolResult` event (P1.6 I5).
    NotToolResult,
    /// `permission.answer`: no prompt with that id is pending, or it was already answered (P2.4 A3).
    NotPending,
    /// `permission.answer`: `alwaysAllow` was not offered for that prompt (P2.4 A3, N2).
    NotOffered,
    /// `rules.remove`: no such rule in the project's rules file, or not an allow rule for a prompt's Undo (P2.4 AU3, O9 RW3).
    UnknownRule,
    /// `rules.acknowledge`, `rules.add`, `projectConfig.*`, `toolServers.acceptChange`, `toolServers.putBack`: the file's hash is not the one given (P2.4 R7, O9 RW2, O1 W4, P3).
    HashMismatch,
    /// `task.*`: the chat has no open task (P2.5 X5).
    NoOpenTask,
    /// `task.*`: the chat's clone is still being made (P2.5 X5).
    WorkspaceBusy,
    /// `task.markDone`, `task.close`: the task commit failed, with `data.message`; the task stays open (P2.5 C5).
    CommitFailed,
    /// `task.discard`: the discard failed, with `data.message`; the task stays open (P2.5 X5, P2.2 D2).
    DiscardFailed,
    /// `task.discard`, `task.bringBack`: the chat is read-only, so there is nothing to discard or bring back (P2.5 X5, P2.8 H3).
    ReadOnly,
    /// `task.bringBack`: the chat has no finished task waiting to be brought back (P2.8 H3).
    NoTaskToBringBack,
    /// `task.bringBack`: a choice names a path that isn't in the change, or one twice (#304 P3).
    BadChoice,
    /// `task.bringBack`: "keep mine" while a task is open (#304 K4).
    KeepNeedsAll,
    /// `gate.answer`, `review.answer`: the card is not the chat's pending one (O3 P4, O6 A2).
    UnknownCard,
    /// `autoNotice.acknowledge`: the version is not the current notice's (A3 M5).
    StaleNotice,
    /// `autoNotice.acknowledge`, `projectConfig.*`, `rules.list`, `rules.add`: no project has that id (A3 M5, O1 P5, O9 RW2).
    UnknownProject,
    /// `chat.setMode` to `auto`: the project hasn't acknowledged the current notice (A3 M7).
    NoticeNotAcknowledged,
    /// `chat.setMode` to `auto`: this build doesn't offer Auto (A3 M6, M7).
    AutoUnavailable,
    /// `permission.scriptText`: no kept script for that prompt and path (A3 S8).
    UnknownScript,
    /// `projectConfig.set`: the config changed outside the app and waits for an acknowledge (O1 W3).
    ConfigHeld,
    /// `projectConfig.set`, `projectConfig.acknowledge`: the config file can't be used (O1 W3, P3).
    ConfigUnreadable,
    /// `projectConfig.set`: a value breaks a rule, named in `data.field`, or the file would be over 1 MiB (O1 W5).
    InvalidConfig,
    /// The chat is an onboarding chat, which takes no message, mode or task action (O7 H3 to H5).
    OnboardingChat,
    /// `onboarding.start`: the project already has an active onboarding chat (O7 G2).
    OnboardingRunning,
    /// `rules.add`: an allow rule, a wrong mix of fields, or a pattern that can't be used (O9 RW2).
    InvalidRule,
    /// `rules.add`, `rules.remove` from the list: the rules changed outside the app and wait for an acknowledge (O9 RW2, RW3).
    RulesHeld,
    /// `rules.add`, `rules.remove` from the list: the rules file can't be read (O9 RW2, RW3).
    RulesUnreadable,
    /// `review.answer`: Bring back at `inspect` without every flagged section, or the diff, opened (O6 A2).
    SectionsNotOpened,
    /// `review.diff`, `task.diff`: the path is not one the change lists (O6 P4, b4 DM2).
    UnknownPath,
    /// `task.changes`, `task.diff`: the task has no commit, and no gate card that waits holds its tree (b4 DM4).
    NoChange,
    /// `provider.setKey`: an admin key or a login token (Claude C3 K3).
    NotAnApiKey,
    /// `provider.setKey`: a Claude key given for Gemini (Claude C3 K3).
    WrongProvider,
    /// `provider.setKey`: not a Claude key, given for Claude (Claude C3 K3).
    NotAClaudeKey,
    /// A picture method, `chat.send` or `chat.queue`: the chat has no such picture, or it may not be used here (b8 WA1).
    UnknownPicture,
    /// `chat.send`, `chat.queue`: over five pictures in one message (b8 IN2).
    TooManyPictures,
    /// The task, or the message that would open one, holds as many pictures as it can (b8 MG6).
    PicturesFull,
    /// `chat.send`, `chat.queue`: the chat's model can't read pictures (b8 MG8).
    PicturesUnsupported,
    /// `chat.addPicture`: neither a PNG nor a JPEG (b8 IN2).
    NotAPicture,
    /// `chat.addPicture`: the file is over 10 MB (b8 IN2).
    PictureTooManyBytes,
    /// `chat.addPicture`: too many pixels (b8 IN2).
    PictureTooManyPixels,
    /// `chat.addPicture`: the file is broken or cut (b8 IN4).
    PictureUnreadable,
    /// `chat.addPicture`: still over 2 MB when made smaller (b8 IN6).
    PictureStaysTooLarge,
    /// `chat.addPicture`: reading it took over 10 seconds (b8 IN7).
    PictureTooSlow,
    /// `chat.addPicture`: a picture never stopped being read, so pictures are off until svapna starts anew (b8 IN7).
    PicturesOff,
    /// `chat.setModel`, `models.set`: neither offered here nor the model the chat was created on (Claude C4 S1, J1).
    UnknownModel,
    /// `chat.setThinkingLevel`: the chat's model doesn't have this level (TH5).
    UnsupportedLevel,
    /// `models.set`: no such job (Claude C4 J1).
    UnknownJob,
    /// `models.set`: this svapna doesn't let the model's provider do the job yet (Claude C4 J1).
    NotReleased,
    /// `models.set` for dreams: the user hasn't said yes to the model's provider (Claude C4 J1).
    NeedsYes,
    /// `chat.moveBranch`: a task is open (catch-up M2).
    TaskOpen,
    /// `chat.moveBranch`: the folder failed P2.2 N1's checks; `message` says which.
    CheckoutNotReady,
    /// `chat.moveBranch`: the folder is on a third branch by now, see [`crate::BranchChangedData`].
    BranchChanged,
    /// `chat.send` and `chat.queue`: a Stop ended the wait before the task opened, so nothing was stored (catch-up R2).
    Stopped,
    /// `chat.send` and `chat.queue`: taking in the folder's changes could not be finished; nothing was stored, and the next message tries again (catch-up R2).
    CatchUpFailed,
    /// `pending.add`: there are no words after the command (D9 M5).
    Empty,
    /// `pending.add`, `project.setPreferences`: a text has over 300 characters, or the whole box is too large (D9 M5).
    TooLong,
    /// `pending.add`: the user didn't type all of it (D9 W3).
    Pasted,
    /// `pending.add`, `project.setPreferences`: it holds a secret, named in `data.name` (D9 W7).
    Secret,
    /// `pending.add`, `project.setPreferences`: it has a character no line may have, `data.codePoint` (D9 W7).
    BadText,
    /// `pending.add`, `project.setPreferences`: the project has its 50 items (D9 W6).
    ListFull,
    /// `pending.add`, `project.setPreferences`: the secrets to look for can't be listed (D9 W7).
    SecretsUnavailable,
    /// `pending.*`, `project.setPreferences`: what a dream did isn't settled, or a write failed; the same call can be made again (D9 M5).
    DreamStateBusy,
    /// `pending.*`, `project.setPreferences`, `project.preferences`: what dreams remember, or the box's file, can't be used (D9 M5).
    DreamStateUnavailable,
    /// `chat.find`, `chat.search`, `chat.files`: the words are too long, or there are none or too many (b2 FC7, SE4, AT5).
    InvalidQuery,
    /// `chat.find`, `chat.search`: the same window asked again before the answer (b2 FC7, SE4).
    Superseded,
    /// `toolServers.*`: the accepted list has no server with that id (V2.6 MCP1).
    UnknownServer,
    /// `toolServers.add`, `toolServers.edit`: `data.field` breaks a rule, named in `data.problem` (V2.6 MCP1 C5).
    InvalidServer,
    /// `toolServers.edit`: the kept value in `data.field` can't stay, so it has to be entered again (V2.6 MCP1 K6).
    EnterKeyAgain,
    /// `toolServers.*`: the list changed outside the app, and this server is part of it (V2.6 MCP1 R4).
    ToolServersHeld,
    /// `toolServers.*`: the list file can't be read (V2.6 MCP1 L3).
    ToolServersUnreadable,
    /// `toolServers.edit`: the entry is another one by now (V2.6 MCP1).
    OutOfDate,
    /// `toolServers.add`, `toolServers.edit`: the key store didn't take the key, so nothing changed (V2.6 MCP1 K5).
    KeyNotStored,
    /// `toolServers.edit`: the key store can't be read (V2.6 MCP1 K3).
    KeyUnavailable,
    /// `toolServers.refresh`: it is a program, and only a chat starts one (V2.6 MCP2 part 9).
    NotAService,
}

/// The `data` of a -32602 answer that carries a reason (S37).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InvalidParamsData {
    /// What was wrong.
    pub reason: InvalidParamsReason,
    /// The pending ask, for `projectAskPending` (P1.4 M1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_id: Option<String>,
    /// The chat's last seq, for `seqAhead` (P1.5 P3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub last_seq: Option<u64>,
    /// What failed, for `commitFailed` and `discardFailed` (P2.5 C5, X5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The first failing field, for `invalidConfig` (O1 W5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// The secret's name, never its value, for `secret` (D9 M5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The character, for `badText` (D9 M5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_point: Option<u32>,
    /// The box's line that was refused, from 1 (D9 M5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// What is wrong with `field`, for `invalidServer` (V2.6 MCP1 C5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<ToolServerProblem>,
}

impl InvalidParamsData {
    /// A reason with nothing more to say.
    #[must_use]
    pub const fn of(reason: InvalidParamsReason) -> Self {
        Self {
            reason,
            ask_id: None,
            last_seq: None,
            message: None,
            field: None,
            name: None,
            code_point: None,
            line: None,
            problem: None,
        }
    }
}

/// Why a store file could not be used, in a -32010 answer (S43).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StoreDamagedReason {
    /// The file is missing, not valid JSON, or does not match its name (S6).
    Damaged,
    /// The file has a higher schema version than this build knows (R1).
    NewerFormat,
    /// The file stayed locked by another process for 2 seconds (R6).
    Locked,
}

/// The `data` of a -32010 (store damaged) answer (S37, S43).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreDamagedData {
    /// Why the file could not be used.
    pub reason: StoreDamagedReason,
    /// The file, relative to svapna home.
    pub file: String,
}
