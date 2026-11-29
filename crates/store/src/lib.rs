//! svapna's plain-file store (P1.2): chats, task records, the product log,
//! the usage meter, `config.toml` and project identity, all under svapna
//! home. No database engine (N4); nothing goes inside the user's repo (N1);
//! no secret is ever written (N3).
//!
//! - [`Store`]: the handle, rooted at an explicit folder, with an injectable
//!   [`Clock`] (S10).
//! - Chats ([`Store::create_chat`], [`Store::append_message`],
//!   [`Store::record_user_message`], [`Store::delete_chat`], ...): append-only
//!   JSONL with schema versions, torn-line handling and `.torn` files (R1 to
//!   R8, R3-1, R3-3, S2 to S9, S41).
//! - Usage ([`Store::record_model_call`], [`Store::usage_totals`]): meter rows
//!   and totals rebuilt from them (U1 to U4, S40).
//! - Config ([`load_config`], [`set_config_value`]): C1 to C4, S12, S13, S35.
//! - Project identity ([`ProjectResolver`], [`locate_git`]): P1 to P4, S15 to
//!   S18, S24 to S34, S39.
//! - [`layout`]: where every file lives (D).

mod chat;
mod clock;
mod config;
mod error;
mod fsx;
pub mod git;
mod ids;
mod jsonl;
pub mod layout;
mod project;
mod queue;
mod store;
mod usage;

pub use chat::{
    ChatMeta, ChatState, DELETED_TASKS_RETENTION, LoadedChat, QUEUE_ID_FIELD, USER_MESSAGE_TYPE,
    UserMessageError, user_message_from_wire,
};
pub use clock::{Clock, SystemClock, rfc3339_utc};
pub use config::{
    BUDGET_TOKENS_RANGE, Config, ConfigValue, ConfigWarning, ContextBudgets,
    DEFAULT_LAYER1_RETRIES, DEFAULT_RESUME_AFTER_RESTART, DEFAULT_SHELL_MAX_TIMEOUT_SECONDS,
    DEFAULT_SHELL_TIMEOUT_SECONDS, DEFAULT_WAKE_MODEL, INPUT_TPM_RANGE, LoadedConfig,
    SetConfigError, is_valid_model_name, load_config, set_config_value,
};
pub use error::StoreError;
pub use fsx::RETRY_WINDOW;
pub use git::{GitLocatorInputs, git_candidates, locate_git};
pub use ids::{ChatId, IdKind, InvalidId, ProjectId, Provider, is_lowercase_uuid};
pub use jsonl::{SCHEMA_VERSION, torn_path};
pub use project::{
    AnswerError, Ask, Candidate, GitStatus, NEW_PROJECT_CHOICE, Project, ProjectResolver,
    Resolution, ResolveError, canonical_path,
};
pub use queue::{ChatQueue, QueueEntry};
pub use store::{STALE_TEMP_AGE, Store};
pub use usage::{MeterRow, ModelCall, RoleTotals, UsageListener, UsageTotals};
