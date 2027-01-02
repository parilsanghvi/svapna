//! Every wire type of svapna's daemon protocol (P1.1 P1); the TypeScript types are generated (P2).

mod auto;
mod catch_up;
mod changes;
mod chat;
mod dream;
mod envelope;
mod error;
mod finding;
mod gate;
mod memory;
mod models;
mod nights;
mod pending;
mod permission;
mod plan;
mod project;
mod project_config;
mod provider;
mod review;
mod secret;
mod tool_servers;
mod usage;
mod version;
mod workspace;

pub use auto::{
    AUTO_NOTICE_VERSION, AUTO_RELEASED, AutoAvailability, AutoClass, AutoDegraded,
    AutoNoticeAcknowledgeParams, AutoNoticeAcknowledgeResult, AutoNoticeStatusParams, AutoOutcome,
    AutoStage, BlockEntry, ChatAutoDegradedParams, CompletionJudgeUsage, DiffAgainst, DiffEntry,
    JudgeCause, JudgeUsage, PermissionScriptTextParams, PermissionScriptTextResult, PromptStop,
    RoleUsage, ScriptPin, ScriptView, TaskUsage, Unheld,
};
pub use catch_up::{
    BranchAt, BranchChangedData, CatchUpSkipReason, CatchUpTotals, ChatMove, ChatMoveBranchParams,
    ChatMoveBranchResult, LeftOut,
};
pub use changes::{HiddenWhy, TaskChange, TaskChangesParams, TaskChangesResult, TaskDiffParams};
pub use chat::{
    BringBackChoice, BringBackClash, BringBackClashKind, BringBackHeldReason, BringBackKeep,
    ChatCancelParams, ChatCancelResult, ChatCreateParams, ChatCreateResult, ChatEvent,
    ChatGetParams, ChatGetResult, ChatInfo, ChatKind, ChatListParams, ChatListResult,
    ChatQueueChangedParams, ChatQueueParams, ChatQueueResult, ChatRenameParams, ChatRenameResult,
    ChatResumeParams, ChatResumeResult, ChatSendParams, ChatSendResult, ChatState,
    ChatStateChangedParams, ChatSubscribeParams, ChatSubscribeResult, ChatToolResultParams,
    ChatToolResultResult, ChatUnqueueParams, ChatUnqueueResult, ChatUnsubscribeParams,
    ChatUnsubscribeResult, ChatWaitsFor, HarnessNoteKind, MessageRole, QueueNotice, QueuedMessage,
    ResumeCause, RetryingReason, ShellName, StopReason, StoredChatEvent, SubscriptionEndedParams,
    SubscriptionEndedReason, TaskActionParams, TaskActionResult, TaskBringBackParams,
    TaskBringBackResult, TaskChecks, TaskClosedAs, TaskClosedBy, TaskMemory, TaskMemoryScope,
    TaskRunState, ToolResultOutcome,
};
pub use dream::{
    DreamActivity, DreamNowParams, DreamNowRefusal, DreamNowResult, DreamSize, DreamStatus,
    DreamStatusParams, DreamStep, DreamWhy, WindowOpenParams, WindowOpenResult,
};
pub use envelope::{
    ErrorObject, ErrorResponse, JsonRpcVersion, Notification, Request, RequestId, Response,
    SuccessResponse,
};
pub use error::ErrorCode;
pub use finding::{
    ChatFilesParams, ChatFilesResult, ChatFindParams, ChatFindResult, ChatSearchParams,
    ChatSearchResult, ChatStopSearchResult, FoundChat, FoundLine, FoundResult, TextRange,
};
pub use gate::{
    CompletionCause, CompletionResult, CompletionSource, CompletionVerdict, GateAnswerParams,
    GateAnswerResult, GateCardAnswer, GateCause, GateChange, GateCheck, GateCheckResult,
    GateConfigEdit, GateFailed, GateFlag, GateLayer, GateLayerKind, GateLayerState,
    GateNotRunReason, GateOutput, GatePathStatus, GatePlan, GateResult, GateSurface,
    GateSurfaceClass, PromptGateCheck, TaskGate,
};
pub use memory::{
    MEMORY_MAX_BODY_BYTES, MEMORY_MAX_CODE_REFS, MEMORY_MAX_CONFLICT_LINKS, MEMORY_MAX_EVIDENCE,
    MEMORY_MAX_MODEL_CHARS, MEMORY_MAX_OPEN_LINKS, MEMORY_MAX_OPEN_WHEN_CHARS,
    MEMORY_MAX_REF_BRANCH_CHARS, MEMORY_MAX_REF_PATH_CHARS, MEMORY_MAX_REF_SYMBOL_CHARS,
    MEMORY_MAX_SNIPPET_CHARS, MEMORY_MAX_SUMMARY_CHARS, MEMORY_MAX_TITLE_CHARS,
    MemoryAcknowledgeParams, MemoryAction, MemoryActor, MemoryAuthor, MemoryCancelCheckParams,
    MemoryCancelCheckResult, MemoryCap, MemoryChatNotice, MemoryChatNoticesParams,
    MemoryChatNoticesResult, MemoryCheckCodeRefsParams, MemoryCheckCodeRefsResult,
    MemoryCheckOutsideParams, MemoryCheckOutsideResult, MemoryCodeRef, MemoryCount,
    MemoryCountsParams, MemoryCountsResult, MemoryCreateParams, MemoryDeleteParams,
    MemoryDeletePreviewParams, MemoryDeletePreviewResult, MemoryDeletedItem, MemoryDeletedParams,
    MemoryDeletedResult, MemoryDraft, MemoryDroppedLink, MemoryEditParams, MemoryEvidence,
    MemoryFileChange, MemoryFileKind, MemoryGetStatusParams, MemoryGraphParams, MemoryGraphResult,
    MemoryGroupParams, MemoryGuardCheck, MemoryGuardFound, MemoryHeadParams, MemoryHeadResult,
    MemoryHistoryParams, MemoryHistoryResult, MemoryItem, MemoryKind, MemoryLink, MemoryLinkedFrom,
    MemoryLive, MemoryNode, MemoryNodeParams, MemoryNodeResult, MemoryNoticeReason,
    MemoryNoticeState, MemoryOrphans, MemoryOutsideChangeParams, MemoryOutsideChangeResult,
    MemoryOutsideEntry, MemoryOutsideFault, MemoryOutsideFileParams, MemoryOutsideFileResult,
    MemoryPinParams, MemoryProblem, MemoryProblemCode, MemoryReadFailed, MemoryReason,
    MemoryReasonKind, MemoryRecheckParams, MemoryRef, MemoryRefAtCommit, MemoryRefAtTip,
    MemoryRefResult, MemoryRefState, MemoryRefSymbol, MemoryRefTip, MemoryRefusal,
    MemoryRefusedData, MemoryRel, MemoryRelink, MemoryRelinkParams, MemoryRestoreParams,
    MemoryRestorePreviewParams, MemoryRestorePreviewResult, MemoryRevertParams, MemoryScope,
    MemoryScopeInfo, MemoryScopesParams, MemoryScopesResult, MemorySeen, MemorySource,
    MemoryStartFreshParams, MemoryState, MemoryStatus, MemoryUncheckedCause, MemoryUnexpected,
    MemoryVersion, MemoryVersionParams, MemoryVersionResult, MemoryVersionState, MemoryWritten,
    MemoryWrittenMany, MemoryWrittenOne,
};
pub use models::{
    ChatSetModelParams, ChatSetModelResult, ChatSetThinkingLevelParams, ChatSetThinkingLevelResult,
    JobModel, JobModels, ModelJob, ModelThinking, ModelsSetParams, ModelsSetResult,
};
pub use nights::{
    ChatDeletePreviewParams, ChatDeletePreviewResult, ChatGoes, ChatMemory, ChatStays, ChatWaiting,
    DreamAcceptParams, DreamAcceptResult, DreamBench, DreamChangedParams, DreamChecking,
    DreamCompared, DreamConfidence, DreamConsentParams, DreamConsentResult, DreamCost, DreamCounts,
    DreamDropRejectionParams, DreamDropRejectionResult, DreamDrops, DreamFault, DreamGone,
    DreamGoneWhy, DreamItem, DreamItemState, DreamItemsParams, DreamItemsResult, DreamLearned,
    DreamLearning, DreamLearningNow, DreamMark, DreamMarksParams, DreamMarksResult,
    DreamMemoryParams, DreamMemoryResult, DreamModels, DreamModelsChange, DreamMoment,
    DreamMomentWhy, DreamNamed, DreamNeed, DreamNeedWhat, DreamNoRate, DreamNotDone,
    DreamNotDoneWhy, DreamNote, DreamNoteSeenParams, DreamNoteSeenResult, DreamNotesParams,
    DreamNotesResult, DreamOutcome, DreamPart, DreamPrice, DreamRefusal, DreamRefusedData,
    DreamRejectParams, DreamRejectResult, DreamReportParams, DreamReportResult, DreamRunEnd,
    DreamRunEntry, DreamRunParams, DreamRunResult, DreamRunsParams, DreamRunsResult,
    DreamSetSettingsParams, DreamSetSettingsResult, DreamSettingsParams, DreamSettingsResult,
    DreamShare, DreamSource, DreamStartFreshParams, DreamStartFreshResult, DreamStateFault,
    DreamStopParams, DreamStopResult, DreamUndoLists, DreamUndoParams, DreamUndoPreviewParams,
    DreamUndoPreviewResult, DreamUndoResult, DreamUndoStays, DreamUndoWhy, DreamUndone,
    DreamWindow,
};
pub use pending::{
    PendingAddParams, PendingAddResult, PendingAdded, PendingChangedParams, PendingDropParams,
    PendingDropResult, PendingHiddenWhy, PendingItem, PendingListParams, PendingListResult,
    PendingState, PreferencesSkipped, ProjectPreferencesParams, ProjectPreferencesResult,
    ProjectSetPreferencesParams, ProjectSetPreferencesResult,
};
pub use permission::{
    ChatMode, ChatSetModeParams, ChatSetModeResult, NewRule, OutsideRests, OutsideRuleView,
    OutsideServerState, PermissionAnswer, PermissionAnswerParams, PermissionAnswerResult,
    PermissionReason, RuleChange, RuleChangeKind, RuleClass, RuleVerdict, RuleView,
    RulesAcknowledgeParams, RulesAcknowledgeResult, RulesAddParams, RulesAddResult,
    RulesListParams, RulesListResult, RulesRemoveParams, RulesRemoveResult, RulesState,
    RulesStatusParams,
};
pub use plan::{PlanAcceptParams, PlanAcceptResult};
pub use project::{
    ANSWER_NEW_PROJECT, ConfigWarningParams, FolderGitState, InvalidParamsData,
    InvalidParamsReason, ProjectAnswerParams, ProjectAnswerResult, ProjectAskParams,
    ProjectCandidate, ProjectResolveParams, ProjectResolveResult, ProjectWarningParams,
    ProjectWarningReason, StoreDamagedData, StoreDamagedReason,
};
pub use project_config::{
    ConfigChange, ConfigChangeKind, ConfigProblem, ConfigProblemKind, DEFAULT_FOLDER,
    DEFAULT_GATE_RETRIES, DEFAULT_TIMEOUT_MINUTES, Escalation, MAX_CHECK_NAME_CHARS, MAX_CHECKS,
    MAX_COMMAND_CHARS, MAX_CRITERIA_CHARS, MAX_FOLDER_CHARS, MAX_GATE_RETRIES, MAX_GLOB_CHARS,
    MAX_GLOBS, MAX_INSTALL_CHARS, MAX_TIMEOUT_MINUTES, MIN_TIMEOUT_MINUTES, OnboardingStartParams,
    OnboardingStartResult, ProjectCheck, ProjectConfig, ProjectConfigAcknowledgeParams,
    ProjectConfigAcknowledgeResult, ProjectConfigGetParams, ProjectConfigGetResult,
    ProjectConfigProposal, ProjectConfigSetParams, ProjectConfigSetResult, ProjectConfigState,
    ProjectConfigStatusParams, ProposedCheck, ReviewLevel,
};
pub use provider::{AuthCause, AuthStop, DeclineStop, ProviderId};
pub use review::{
    AgentReview, ReviewAnswer, ReviewAnswerParams, ReviewCardTask, ReviewDetail, ReviewDiffParams,
    ReviewDiffResult, ReviewReason, ReviewRow, ReviewSection, ReviewSectionKind, TaskReview,
};
pub use secret::Secret;
pub use tool_servers::{
    NewToolServer, NewToolServerArg, NewToolServerEnv, NewToolServerSetup, OutsideAsk,
    OutsideBefore, OutsideChange, OutsideCut, OutsideHow, OutsideLeftOut, OutsideLine,
    OutsideResult, OutsideStage, OutsideWhy, TOOL_SERVERS_MISSING, ToolServerArg, ToolServerChange,
    ToolServerChangeKind, ToolServerConnection, ToolServerEnv, ToolServerFailure,
    ToolServerFaultKind, ToolServerKept, ToolServerKeyState, ToolServerProblem, ToolServerSecret,
    ToolServerSetup, ToolServerTool, ToolServerView, ToolServersAddParams, ToolServersAddResult,
    ToolServersDecideParams, ToolServersDone, ToolServersEditParams, ToolServersFault,
    ToolServersListParams, ToolServersListRead, ToolServersListResult, ToolServersRefreshParams,
    ToolServersRefreshResult, ToolServersRemoveParams, ToolServersSetOnParams, ToolServersState,
    ToolServersStatus, ToolServersToolsParams, ToolServersToolsResult,
};
pub use version::{BuildVersion, DaemonAge, daemon_age};
pub use workspace::{
    ChatDeleteParams, ChatDeleteResult, ChatDeletedParams, ChatWorkspaceParams, CopyReport,
    CopySkip, CopySkipReason, IgnoredCopyReport, InstallOutcome, InstallReason, InstallResult,
    KeptReason, ReadOnlyReason, TaskFlag, WorkspaceKind, WorkspaceStage, WorkspaceState,
};

pub use usage::{
    LimitStop, LimitUnit, UsageConfig, UsageGetParams, UsageGetResult, UsageLimitChange,
    UsageLimits, UsagePeriods, UsageProvider, UsageRole, UsageRoom, UsageSetLimitsParams,
    UsageSetLimitsResult, UsedToday,
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The protocol version, raised on any incompatible wire change: 28 since the user can set daily limits (b6).
pub const PROTOCOL_VERSION: u32 = 28;

/// The longest line either side accepts, in bytes, not counting the `\n` (W2, K12).
pub const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// Method and notification names.
pub mod method {
    /// The handshake request; the first message on every connection (H1).
    pub const HELLO: &str = "daemon.hello";
    /// Stops the daemon (L3).
    pub const SHUTDOWN: &str = "daemon.shutdown";
    /// Stores a provider key (P1, handled from P1.3).
    pub const PROVIDER_SET_KEY: &str = "provider.setKey";
    /// The chat event notification (P1, emitted from P1.4).
    pub const CHAT_EVENT: &str = "chat.event";
    /// Creates a chat on a folder (P1.4 M1).
    pub const CHAT_CREATE: &str = "chat.create";
    /// Sends a user message to a chat and runs the agent (P1.4 M2).
    pub const CHAT_SEND: &str = "chat.send";
    /// Lists every chat (P1.4 M3).
    pub const CHAT_LIST: &str = "chat.list";
    /// Reads one chat's meta and stored events (P1.4 M3).
    pub const CHAT_GET: &str = "chat.get";
    /// Stops a chat's running answer or queued resume (P1.5 S1).
    pub const CHAT_CANCEL: &str = "chat.cancel";
    /// Subscribes to a chat's events after a seq, with replay (P1.5 P1).
    pub const CHAT_SUBSCRIBE: &str = "chat.subscribe";
    /// Ends a subscription (P1.5 P4).
    pub const CHAT_UNSUBSCRIBE: &str = "chat.unsubscribe";
    /// Resumes a task cut off by a restart (P1.5 R3).
    pub const CHAT_RESUME: &str = "chat.resume";
    /// The notification that a subscription was dropped (P1.5 P5).
    pub const CHAT_SUBSCRIPTION_ENDED: &str = "chat.subscriptionEnded";
    /// Resolves a picked folder to a project (P1.2 S1).
    pub const PROJECT_RESOLVE: &str = "project.resolve";
    /// Answers a pending project ask (P1.2 S1).
    pub const PROJECT_ANSWER: &str = "project.answer";
    /// The notification for a pending project ask (P1.2 P3, S1).
    pub const PROJECT_ASK: &str = "project.ask";
    /// The notification for a folder git is missing for or refused (P1.2 S28).
    pub const PROJECT_WARNING: &str = "project.warning";
    /// The notification for config warnings, after the handshake (P1.2 C3, S14).
    pub const CONFIG_WARNING: &str = "daemon.configWarning";
    /// Queues a message mid-answer, or delivers it at once (P1.6 Q1).
    pub const CHAT_QUEUE: &str = "chat.queue";
    /// Removes a pending or returned queue entry (P1.6 Q1).
    pub const CHAT_UNQUEUE: &str = "chat.unqueue";
    /// The notification that a chat's queue changed (P1.6 Q4).
    pub const CHAT_QUEUE_CHANGED: &str = "chat.queueChanged";
    /// The notification that a chat's state changed (P1.6 I7).
    pub const CHAT_STATE_CHANGED: &str = "chat.stateChanged";
    /// Reads the stored model copy of one tool result (P1.6 I5).
    pub const CHAT_TOOL_RESULT: &str = "chat.toolResult";
    /// Counts words in a chat's tool results (b2 FC7).
    pub const CHAT_FIND: &str = "chat.find";
    /// Searches the titles and messages of all chats (b2 SE4).
    pub const CHAT_SEARCH: &str = "chat.search";
    /// Ends the window's running `chat.search` (b2 SE4).
    pub const CHAT_STOP_SEARCH: &str = "chat.stopSearch";
    /// Lists the chat's files that match what follows an @ (b2 AT5).
    pub const CHAT_FILES: &str = "chat.files";
    /// Says whether a provider key is stored (P1.6 I6).
    pub const PROVIDER_HAS_KEY: &str = "provider.hasKey";
    /// Removes a provider's stored key (Claude C3 K2).
    pub const PROVIDER_REMOVE_KEY: &str = "provider.removeKey";
    /// The notification with today's usage totals (P1.6 I4).
    pub const USAGE_TOTALS: &str = "usage.totals";
    /// What svapna used in each period, with the daily limits (b6 PR1).
    pub const USAGE_GET: &str = "usage.get";
    /// Sets or clears daily limits (b6 PR2).
    pub const USAGE_SET_LIMITS: &str = "usage.setLimits";
    /// The notification of a chat's workspace state (P2.2 S2).
    pub const CHAT_WORKSPACE: &str = "chat.workspace";
    /// Deletes a chat and its clone (P2.2 X1).
    pub const CHAT_DELETE: &str = "chat.delete";
    /// What rests on a chat, before it is deleted (V2.5 D10a CD1).
    pub const CHAT_DELETE_PREVIEW: &str = "chat.deletePreview";
    /// The notification that a chat was deleted (P2.2 PR1).
    pub const CHAT_DELETED: &str = "chat.deleted";
    /// Answers a pending permission prompt or init offer (P2.4 A3, N2).
    pub const PERMISSION_ANSWER: &str = "permission.answer";
    /// Lists a project's user rules (O9 RW1).
    pub const RULES_LIST: &str = "rules.list";
    /// Adds a deny or ask rule to a project's rules file (O9 RW2).
    pub const RULES_ADD: &str = "rules.add";
    /// Removes one rule from a project's rules file (P2.4 AU3, O9 RW3).
    pub const RULES_REMOVE: &str = "rules.remove";
    /// Acknowledges a rules file changed outside the app (P2.4 R7).
    pub const RULES_ACKNOWLEDGE: &str = "rules.acknowledge";
    /// Sets a chat's permission mode (P2.4 M2).
    pub const CHAT_SET_MODE: &str = "chat.setMode";
    /// Changes a chat's model from its next request on (Claude C4 S1).
    pub const CHAT_SET_MODEL: &str = "chat.setModel";
    /// Changes how hard a chat's model thinks, from its next request on (TH5).
    pub const CHAT_SET_THINKING_LEVEL: &str = "chat.setThinkingLevel";
    /// Changes the model of a job of svapna (Claude C4 J1).
    pub const MODELS_SET: &str = "models.set";
    /// The notification of the model each job uses now (Claude C4 J5).
    pub const MODELS_CHANGED: &str = "models.changed";
    /// Gives a chat the user's own name (pol6 RN6).
    pub const CHAT_RENAME: &str = "chat.rename";
    /// The notification of a project's rules state (P2.4 R7).
    pub const RULES_STATUS: &str = "rules.status";
    /// Lists a project's outside tool servers (V2.6 MCP1).
    pub const TOOL_SERVERS_LIST: &str = "toolServers.list";
    /// Adds a tool server (V2.6 MCP1).
    pub const TOOL_SERVERS_ADD: &str = "toolServers.add";
    /// Replaces a tool server's settings (V2.6 MCP1).
    pub const TOOL_SERVERS_EDIT: &str = "toolServers.edit";
    /// Turns a tool server on or off (V2.6 MCP1).
    pub const TOOL_SERVERS_SET_ON: &str = "toolServers.setOn";
    /// Removes a tool server and its keys (V2.6 MCP1).
    pub const TOOL_SERVERS_REMOVE: &str = "toolServers.remove";
    /// Accepts a list changed outside the app (V2.6 MCP1 R3).
    pub const TOOL_SERVERS_ACCEPT_CHANGE: &str = "toolServers.acceptChange";
    /// Writes the last accepted list back (V2.6 MCP1 R7).
    pub const TOOL_SERVERS_PUT_BACK: &str = "toolServers.putBack";
    /// The notification that the list of tool servers, or its state, changed (V2.6 MCP1).
    pub const TOOL_SERVERS_CHANGED: &str = "toolServers.changed";
    /// Reads a service's tools now (V2.6 MCP2).
    pub const TOOL_SERVERS_REFRESH: &str = "toolServers.refresh";
    /// The tools of a server's saved list (V2.6 MCP5 D1).
    pub const TOOL_SERVERS_TOOLS: &str = "toolServers.tools";
    /// The notification that a tool server's tools were read, or couldn't be (V2.6 MCP2).
    pub const TOOL_SERVERS_LIST_READ: &str = "toolServers.listRead";
    /// Closes a chat's open task as done (P2.5 X2).
    pub const TASK_MARK_DONE: &str = "task.markDone";
    /// Closes a chat's open task as abandoned, keeping its changes (P2.5 X3).
    pub const TASK_CLOSE: &str = "task.close";
    /// Discards a chat's open task's changes (P2.5 X4).
    pub const TASK_DISCARD: &str = "task.discard";
    /// Brings a chat's finished tasks not yet brought back into the user's checkout (P2.8 H3).
    pub const TASK_BRING_BACK: &str = "task.bringBack";
    /// Moves a chat to the branch its folder is on (catch-up M1).
    pub const CHAT_MOVE_BRANCH: &str = "chat.moveBranch";
    /// Answers a pending gate card (O3 P4).
    pub const GATE_ANSWER: &str = "gate.answer";
    /// Accepts a chat's waiting plan (b7 PL5).
    pub const PLAN_ACCEPT: &str = "plan.accept";
    /// Answers a pending review card (O6 P3).
    pub const REVIEW_ANSWER: &str = "review.answer";
    /// One path's diff over a pending review card's change (O6 P4).
    pub const REVIEW_DIFF: &str = "review.diff";
    /// The files one finished or held task changed (b4 DM1).
    pub const TASK_CHANGES: &str = "task.changes";
    /// One path's diff over that change (b4 DM2).
    pub const TASK_DIFF: &str = "task.diff";
    /// Acknowledges a project's Auto risk notice (A3 M5).
    pub const AUTO_NOTICE_ACKNOWLEDGE: &str = "autoNotice.acknowledge";
    /// The notification of a project's acknowledged notice version (A3 M5).
    pub const AUTO_NOTICE_STATUS: &str = "autoNotice.status";
    /// The notification of a chat's degraded Auto causes (A3 D3).
    pub const CHAT_AUTO_DEGRADED: &str = "chat.autoDegraded";
    /// Reads the whole kept copy of a script a prompt showed (A3 S8).
    pub const PERMISSION_SCRIPT_TEXT: &str = "permission.scriptText";
    /// Reads a project's config and its status (O1 P1).
    pub const PROJECT_CONFIG_GET: &str = "projectConfig.get";
    /// Writes a project's config (O1 P2).
    pub const PROJECT_CONFIG_SET: &str = "projectConfig.set";
    /// Acknowledges a project config changed outside the app (O1 P3).
    pub const PROJECT_CONFIG_ACKNOWLEDGE: &str = "projectConfig.acknowledge";
    /// The notification of a project config's status (O1 P4).
    pub const PROJECT_CONFIG_STATUS: &str = "projectConfig.status";
    /// Starts an onboarding chat on a folder (O7 G1, P1).
    pub const ONBOARDING_START: &str = "onboarding.start";
    /// Memory's status, after a look for an outside change (M4 ST3).
    pub const MEMORY_GET_STATUS: &str = "memory.getStatus";
    /// Which scopes memory holds (M4 RD2).
    pub const MEMORY_SCOPES: &str = "memory.scopes";
    /// A scope's memories and their links (M4 RD3).
    pub const MEMORY_GRAPH: &str = "memory.graph";
    /// One memory in full (M4 RD4).
    pub const MEMORY_NODE: &str = "memory.node";
    /// The commits that changed a memory (M4 RD5).
    pub const MEMORY_HISTORY: &str = "memory.history";
    /// A memory as it was at an earlier commit (M4 RD6).
    pub const MEMORY_VERSION: &str = "memory.version";
    /// A scope's deleted memories (M4 RD7).
    pub const MEMORY_DELETED: &str = "memory.deleted";
    /// The files a change made outside svapna touched (M4 OC1).
    pub const MEMORY_OUTSIDE_CHANGE: &str = "memory.outsideChange";
    /// The diff of one of those files (M4 OC3).
    pub const MEMORY_OUTSIDE_FILE: &str = "memory.outsideFile";
    /// What accepting a change made outside svapna would be refused for (M4 OC5).
    pub const MEMORY_CHECK_OUTSIDE: &str = "memory.checkOutside";
    /// Adds a memory (M4 OP1).
    pub const MEMORY_CREATE: &str = "memory.create";
    /// Changes a memory (M4 OP2).
    pub const MEMORY_EDIT: &str = "memory.edit";
    /// Pins or unpins a memory (M4 OP3).
    pub const MEMORY_PIN: &str = "memory.pin";
    /// Gives memories new links (M4 OP4).
    pub const MEMORY_RELINK: &str = "memory.relink";
    /// Moves entries under a new memory (M4 OP5).
    pub const MEMORY_GROUP: &str = "memory.group";
    /// What deleting a memory would do (M4 OP6).
    pub const MEMORY_DELETE_PREVIEW: &str = "memory.deletePreview";
    /// Deletes a memory (M4 OP7).
    pub const MEMORY_DELETE: &str = "memory.delete";
    /// What restoring a version would give (M4 OP8).
    pub const MEMORY_RESTORE_PREVIEW: &str = "memory.restorePreview";
    /// Restores a version or a deleted memory (M4 OP9).
    pub const MEMORY_RESTORE: &str = "memory.restore";
    /// Accepts a change made outside svapna (M4 OP10).
    pub const MEMORY_ACKNOWLEDGE: &str = "memory.acknowledge";
    /// Undoes a change made outside svapna (M4 OP11).
    pub const MEMORY_REVERT: &str = "memory.revert";
    /// Sets memory aside and starts an empty one (M4 OP12).
    pub const MEMORY_START_FRESH: &str = "memory.startFresh";
    /// Runs memory's start steps again (M4 OP13).
    pub const MEMORY_RECHECK: &str = "memory.recheck";
    /// Whether what code references point at is still there (M4 CC1).
    pub const MEMORY_CHECK_CODE_REFS: &str = "memory.checkCodeRefs";
    /// Gives up a running check (M4 CC5).
    pub const MEMORY_CANCEL_CHECK: &str = "memory.cancelCheck";
    /// The branch and commit a project is at (M4 CC6).
    pub const MEMORY_HEAD: &str = "memory.head";
    /// How often recent tasks used a scope's memories (M4 CN1).
    pub const MEMORY_COUNTS: &str = "memory.counts";
    /// A chat's tasks that opened while memory was held or unavailable (M4 CN4).
    pub const MEMORY_CHAT_NOTICES: &str = "memory.chatNotices";
    /// Notification: memory's status (M4 ST2).
    pub const MEMORY_STATUS: &str = "memory.status";
    /// Puts what the user said after `/remember` on the project's waiting list (D9 M1).
    pub const PENDING_ADD: &str = "pending.add";
    /// A project's waiting list (D9 M3).
    pub const PENDING_LIST: &str = "pending.list";
    /// Takes an item off its list (D9 M4).
    pub const PENDING_DROP: &str = "pending.drop";
    /// The notification that a project's waiting list changed (D9 I).
    pub const PENDING_CHANGED: &str = "pending.changed";
    /// Saves a project's preferences box (D9 M2).
    pub const PROJECT_SET_PREFERENCES: &str = "project.setPreferences";
    /// Reads a project's preferences box (D9 M2).
    pub const PROJECT_PREFERENCES: &str = "project.preferences";
    /// Starts a dream, or carries on the one that waits (D6 N1).
    pub const DREAM_NOW: &str = "dream.now";
    /// What a dream does now; also the notification that this changed (D6 N5).
    pub const DREAM_STATUS: &str = "dream.status";
    /// The notes of the nights, and what needs the user (D10a SM1).
    pub const DREAM_NOTES: &str = "dream.notes";
    /// The runs that are over (D10a SM1).
    pub const DREAM_RUNS: &str = "dream.runs";
    /// One night in full (D10a SM1).
    pub const DREAM_RUN: &str = "dream.run";
    /// What isn't a live memory (D10a SM1).
    pub const DREAM_ITEMS: &str = "dream.items";
    /// Why a memory has its score (D10a SM1).
    pub const DREAM_MEMORY: &str = "dream.memory";
    /// The marks beside memories (D10a SM1).
    pub const DREAM_MARKS: &str = "dream.marks";
    /// Whether dreams help (D8 SH3).
    pub const DREAM_REPORT: &str = "dream.report";
    /// Marks notes as seen (D10a NO5).
    pub const DREAM_NOTE_SEEN: &str = "dream.noteSeen";
    /// Lets a memory on the bench go live (D10a AC1).
    pub const DREAM_ACCEPT: &str = "dream.accept";
    /// The user's word that a memory or a candidate is wrong (D10a RJ1).
    pub const DREAM_REJECT: &str = "dream.reject";
    /// Takes that word back for a candidate (D10a RJ6).
    pub const DREAM_DROP_REJECTION: &str = "dream.dropRejection";
    /// What an undo of the newest night would do (D10a UD5).
    pub const DREAM_UNDO_PREVIEW: &str = "dream.undoPreview";
    /// Undoes the newest night (D10a UD1).
    pub const DREAM_UNDO: &str = "dream.undo";
    /// Ends dreams for tonight (D10a SM1).
    pub const DREAM_STOP: &str = "dream.stop";
    /// Sets damaged dream state aside (D1 SF).
    pub const DREAM_START_FRESH: &str = "dream.startFresh";
    /// The answer to whether svapna may dream (D10a CO1).
    pub const DREAM_CONSENT: &str = "dream.consent";
    /// The settings of dreams (D10a CO3).
    pub const DREAM_SETTINGS: &str = "dream.settings";
    /// Changes them (D10a CO3).
    pub const DREAM_SET_SETTINGS: &str = "dream.setSettings";
    /// The notification that something of the dreams changed (D10a SM2).
    pub const DREAM_CHANGED: &str = "dream.changed";
    /// Says that a window of svapna is there (D6 S8).
    pub const WINDOW_OPEN: &str = "window.open";
}

/// Params of `provider.hasKey` (P1.6 I6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProviderHasKeyParams {
    /// The provider.
    pub provider: ProviderId,
}

/// Result of `provider.hasKey` (P1.6 I6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProviderHasKeyResult {
    /// Whether a key is stored; nothing else about it.
    pub has_key: bool,
}

/// One provider's totals for the day in `usage.totals` (P1.6 I4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProviderUsage {
    /// The provider's name.
    pub provider: String,
    /// Logical model calls.
    #[ts(type = "number")]
    pub calls: u64,
    /// Input tokens.
    #[ts(type = "number")]
    pub input_tokens: u64,
    /// The part of the input tokens served from the provider's cache.
    #[ts(type = "number")]
    pub cached_input_tokens: u64,
    /// The part of the input tokens written to the provider's cache; absent when it never says (Claude C5 U2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number | null")]
    pub cache_write_tokens: Option<u64>,
    /// Output tokens.
    #[ts(type = "number")]
    pub output_tokens: u64,
    /// The provider's daily limits; absent for one that can have none (b6 PR3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limits: Option<UsageLimits>,
    /// The day's use as the limits count it; absent when the meter can't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub used: Option<UsedToday>,
    /// Whether the provider may be called now.
    pub room: UsageRoom,
}

/// Params of the `usage.totals` notification (P1.6 I4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsageTotalsParams {
    /// The local calendar day, `YYYY-MM-DD`.
    pub day: String,
    /// Each provider's totals for that day.
    pub providers: Vec<ProviderUsage>,
}

/// Params of `daemon.hello` (H1). Frozen across protocol versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HelloParams {
    /// The client's protocol version.
    pub protocol_version: u32,
    /// The client's own build (K1).
    pub client_version: BuildVersion,
    /// The token from `<svapna home>\daemon\token` (H2, K27).
    pub token: Secret,
}

/// Result of a successful `daemon.hello` (H5) and -32003's error data (H4, K13); frozen (H1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HelloResult {
    /// The daemon's protocol version.
    pub protocol_version: u32,
    /// The daemon's build.
    pub daemon_version: BuildVersion,
    /// How many tasks the daemon is running.
    pub running_tasks: u32,
}

/// Why a client asks the daemon to stop (L3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ShutdownReason {
    /// The user quit svapna; always honoured (L3, K6).
    UserQuit,
    /// A newer client replaces an idle older daemon (L3, C3).
    Replace,
}

/// Params of `daemon.shutdown` (L3). Frozen across protocol versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShutdownParams {
    /// Why the client asks.
    pub reason: ShutdownReason,
    /// The client's own build, compared with the daemon's for `replace`.
    pub client_version: BuildVersion,
}

/// Result of an honoured `daemon.shutdown`: the empty object `{}` (L3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ShutdownResult {}

/// Params of the `chat.event` notification: one event of one chat (P1, P1.4 M5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatEventParams {
    /// The chat the event belongs to.
    pub chat_id: String,
    /// The per-chat sequence number, starting at 1.
    #[ts(type = "number")]
    pub seq: u64,
    /// The event.
    pub event: ChatEvent,
    /// When it was stored, RFC 3339 in UTC to the second (UI-2 TM1); absent for `textDelta` and older events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stored_at: Option<String>,
}

/// Where a span of a user message came from (P1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SpanOrigin {
    /// Typed by the user.
    Typed,
    /// Pasted by the user.
    Pasted,
}

/// One span of a user message (P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UserMessageSpan {
    /// The span's text.
    pub text: String,
    /// Typed or pasted.
    pub origin: SpanOrigin,
}

/// A user message: a list of spans (P1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserMessage(pub Vec<UserMessageSpan>);

/// Params of `provider.removeKey` (Claude C3 K2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProviderRemoveKeyParams {
    /// The provider whose key is removed.
    pub provider: ProviderId,
}

/// Result of `provider.removeKey`: the empty object `{}`, also when none was stored (Claude C3 K2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProviderRemoveKeyResult {}

/// Params of `provider.setKey` (K2, V17): a provider and a printable ASCII key of 1 to 512 bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProviderSetKeyParams {
    /// The provider the key is for.
    pub provider: ProviderId,
    /// The key; never printed or logged.
    pub key: Secret,
}

/// Result of `provider.setKey`: the empty object `{}` (P1.3 K2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProviderSetKeyResult {}
