//! svapna's plain-file store (P1.2): no database engine, nothing in the user's repo, no secrets (N1, N3, N4).

mod auto;
mod chat;
mod clock;
mod config;
mod error;
mod fsx;
pub mod git;
mod ids;
mod jsonl;
pub mod layout;
mod limits;
pub mod memory_state;
mod model_state;
mod project;
mod queue;
#[cfg(feature = "test-support")]
pub mod seams;
mod store;
mod usage;
mod workspace;

pub use auto::MAX_SCRIPT_COPY;
pub use chat::{
    Appended, ChatMeta, ChatOrigin, ChatShape, ChatState, DELETED_TASKS_RETENTION, DeletedChat,
    LoadedChat, Purge, QUEUE_ID_FIELD, RecordHead, STORED_AT_FIELD, StartModel, TITLE_CHARS,
    USER_MESSAGE_TYPE, UserMessageError, title_of, user_message_from_wire,
};
pub use clock::{Clock, SystemClock, parse_rfc3339, rfc3339_utc, rfc3339_utc_seconds, utc_months};
pub use config::{
    BUDGET_TOKENS_RANGE, Config, ConfigValue, ConfigWarning, ContextBudgets,
    DEFAULT_LAYER1_RETRIES, DEFAULT_NIGHTLY_TOKENS, DEFAULT_RESUME_AFTER_RESTART,
    DEFAULT_SHELL_MAX_TIMEOUT_SECONDS, DEFAULT_SHELL_TIMEOUT_SECONDS, DEFAULT_WAKE_MODEL,
    DreamSettings, INPUT_TPM_RANGE, LoadedConfig, NIGHTLY_TOKENS_RANGE, SetConfigError,
    is_valid_model_name, load_config, restore_line_endings, set_config_value, set_config_values,
};
pub use error::StoreError;
pub use fsx::{
    FsError, Op, RETRY_WINDOW, is_temp_name, read_whole_file, read_whole_file_capped, remove_entry,
    remove_whole_file, rename_entry, retry, temp_path, write_file_whole,
};
pub use git::{GitLocatorInputs, git_candidates, locate_git};
pub use ids::{ChatId, IdKind, InvalidId, ProjectId, Provider, RunId, is_lowercase_uuid};
pub use jsonl::{JsonlLine, SCHEMA_VERSION, Streamed, Tail, append_lines, read_lines, torn_path};
#[cfg(feature = "test-support")]
pub use limits::unchecked_place_for_tests;
pub use limits::{
    CALLS_LIMIT_RANGE, DAILY_LIMITS, DREAM_ROLES, DailyLimit, DailyLimits, DreamShare, LIMITED,
    LimitChange, LimitUnit, LimitsFile, Looked, METER_RETRY, NoDreamRoom, NoRoom, Pass, Place,
    ProviderLimits, SaveLimitsError, TOKENS_LIMIT_RANGE, Today, Unreadable, Used, limit_key,
};
pub use model_state::{KeptDreams, KeptModels, read_kept_models, write_kept_models};
pub use project::{
    AnswerError, Ask, Candidate, GitStatus, NEW_PROJECT_CHOICE, Owner, Planned, Project,
    ProjectResolver, Resolution, ResolveError, Unwritten, canonical_path,
};
pub use queue::{ChatQueue, QueueEntry};
pub use store::{STALE_TEMP_AGE, Store};
pub use usage::{MeterRow, ModelCall, Periods, RoleTotals, Roles, UsageListener, UsageTotals};
pub use workspace::{CloneConfig, GitIdentity, WorkspaceRecord};
