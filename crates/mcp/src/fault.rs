//! What can go wrong with an outside tool server (V2.6 MCP2, part 10): one kind for the app, one plain sentence for the chat, and the server's own words apart from it.

use svapna_protocol::ToolServerFaultKind as Kind;

use crate::book::ToolServerError;

/// The most characters of a server's own words that are kept (F1).
pub const MAX_SERVER_TEXT_CHARS: usize = 4_000;

/// Why a tool server can't be used, or why a call gave no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// The command names no program on this PC.
    NotInstalled { command: String },
    /// The program couldn't be started, or ended before it answered.
    StartFailed { code: Option<i32>, text: String },
    /// An argument can't be given to a batch file as it is.
    UnsafeArgument,
    /// It wasn't ready in time.
    StartTimedOut { seconds: u64, may_download: bool },
    /// The call took too long.
    CallTimedOut { seconds: u64 },
    /// The program ended by itself.
    EndedByItself { code: Option<i32>, text: String },
    /// The chat has no copy of its own to run a program in.
    NeedsOwnCopy,
    /// The user turned it off, removed it or never had it in this project.
    OffOrGone,
    /// Its entry isn't the one the user was shown.
    ChangedWhileWaiting,
    /// The list of tool servers can't be read.
    ListUnreadable,
    /// The key store can't be read now.
    KeyUnavailable,
    /// A saved value can't be used for this server.
    EnterKeyAgain { field: String },
    /// The service refused the key.
    WrongKey,
    /// The service wants a sign-in, and there is none (V2.6 MCP6).
    NeedsSignIn,
    /// The sign-in has run out.
    SignInAgain,
    /// The sign-in doesn't cover what was asked.
    NeedsMoreRights,
    /// The signed-in account may not do it.
    NotPermitted,
    /// The sign-in couldn't be renewed now.
    SignInNotReached,
    /// The service sends svapna to another address.
    MovedTo { address: String },
    /// Nothing answered at the address.
    NotReached { why: String },
    /// The connection to a service ended before its answer.
    ConnectionBroke,
    /// The certificate doesn't prove the address.
    NotProved,
    /// The service has too much to do.
    Busy { retry_after: Option<String> },
    /// The service failed.
    ServerError { status: u16 },
    /// The answer isn't one of a tool server.
    NotAToolServer,
    /// svapna and the server share no version.
    TooOld {
        theirs: Vec<String>,
        ours: Vec<String>,
    },
    /// A message was over the limit.
    TooLarge { limit_mb: usize },
    /// The tool list never ends or is over a limit.
    ListTooLong,
    /// The server has no such tool, or two with this name.
    UnknownTool { tool: String },
    /// The server asked something in the middle of the call, or started a long job.
    AsksInTheMiddle,
    /// The server answered with an error.
    ServerSaid { text: String },
    /// The user stopped it.
    Stopped,
    /// The start needs a yes that wasn't given.
    NotAllowed,
}

/// A call without a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallFailure {
    /// What went wrong.
    pub fault: Fault,
    /// Whether the server may have done what it was asked (C2).
    pub may_have_run: bool,
}

impl CallFailure {
    /// A call that was never sent.
    #[must_use]
    pub const fn unsent(fault: Fault) -> Self {
        Self {
            fault,
            may_have_run: false,
        }
    }
}

impl Fault {
    /// The kind, as the app gets it.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::NotInstalled { .. } => Kind::NotInstalled,
            Self::StartFailed { .. } => Kind::StartFailed,
            Self::UnsafeArgument => Kind::UnsafeArgument,
            Self::StartTimedOut { .. } => Kind::StartTimedOut,
            Self::CallTimedOut { .. } => Kind::CallTimedOut,
            Self::EndedByItself { .. } => Kind::EndedByItself,
            Self::NeedsOwnCopy => Kind::NeedsOwnCopy,
            Self::OffOrGone => Kind::OffOrGone,
            Self::ChangedWhileWaiting => Kind::ChangedWhileWaiting,
            Self::ListUnreadable => Kind::ListUnreadable,
            Self::KeyUnavailable => Kind::KeyUnavailable,
            Self::EnterKeyAgain { .. } => Kind::EnterKeyAgain,
            Self::WrongKey => Kind::WrongKey,
            Self::NeedsSignIn => Kind::NeedsSignIn,
            Self::SignInAgain => Kind::SignInAgain,
            Self::NeedsMoreRights => Kind::NeedsMoreRights,
            Self::NotPermitted => Kind::NotPermitted,
            Self::SignInNotReached => Kind::SignInNotReached,
            Self::MovedTo { .. } => Kind::MovedTo,
            Self::NotReached { .. } => Kind::NotReached,
            Self::ConnectionBroke => Kind::ConnectionBroke,
            Self::NotProved => Kind::NotProved,
            Self::Busy { .. } => Kind::Busy,
            Self::ServerError { .. } => Kind::ServerError,
            Self::NotAToolServer => Kind::NotAToolServer,
            Self::TooOld { .. } => Kind::TooOld,
            Self::TooLarge { .. } => Kind::TooLarge,
            Self::ListTooLong => Kind::ListTooLong,
            Self::UnknownTool { .. } => Kind::UnknownTool,
            Self::AsksInTheMiddle => Kind::AsksInTheMiddle,
            Self::ServerSaid { .. } => Kind::ServerSaid,
            Self::Stopped => Kind::Stopped,
            Self::NotAllowed => Kind::NotAllowed,
        }
    }

    /// What happened, in svapna's own words; `server` is the name the user typed.
    #[must_use]
    pub fn sentence(&self, server: &str) -> String {
        match self {
            Self::NotInstalled { command } => {
                format!("{server} can't start: there is no program \"{command}\" on this PC.")
            }
            Self::StartFailed { code, .. } => match code {
                Some(code) => format!("{server} ended with code {code} before it was ready."),
                None => format!("{server} could not be started."),
            },
            Self::UnsafeArgument => format!(
                "{server} can't start: its command is a batch file, and Windows can't pass one of the arguments to it safely."
            ),
            Self::StartTimedOut {
                seconds,
                may_download: true,
            } => format!(
                "{server} wasn't ready after {seconds} seconds. A first start may have to download something; the next try goes on from there."
            ),
            Self::StartTimedOut { seconds, .. } => {
                format!("{server} wasn't ready after {seconds} seconds.")
            }
            Self::CallTimedOut { seconds } => {
                format!("{server} gave no answer within {seconds} seconds.")
            }
            Self::EndedByItself { code, .. } => match code {
                Some(code) => format!("{server} ended by itself with code {code}."),
                None => format!("{server} ended by itself."),
            },
            Self::NeedsOwnCopy => format!(
                "{server} is a program, and programs run only in a chat with its own copy of the project. This chat has none."
            ),
            Self::OffOrGone => format!("{server} is turned off or was removed."),
            Self::ChangedWhileWaiting => {
                format!("{server} was changed while the question waited, so nothing was sent.")
            }
            Self::ListUnreadable => "The list of MCP servers can't be read now.".to_owned(),
            Self::KeyUnavailable => {
                format!("The key of {server} can't be read from Windows Credential Manager now.")
            }
            Self::EnterKeyAgain { .. } => {
                format!("The saved key of {server} can't be used. Enter it again in Settings.")
            }
            Self::WrongKey => format!("{server} refused the key."),
            Self::NeedsSignIn => format!(
                "{server} needs a sign-in in the browser first. It starts on svapna's MCP servers page."
            ),
            Self::SignInAgain => format!(
                "The sign-in at {server} has run out. A new one starts on svapna's MCP servers page."
            ),
            Self::NeedsMoreRights => format!(
                "{server} refused this, because the sign-in doesn't cover it. A new sign-in on svapna's MCP servers page can add what is missing."
            ),
            Self::NotPermitted => {
                format!("{server} refused this. The signed-in account may not be allowed to do it.")
            }
            Self::SignInNotReached => format!(
                "The sign-in at {server} couldn't be renewed, because its sign-in server didn't answer as it should."
            ),
            Self::MovedTo { .. } => format!(
                "{server} sends svapna on to another address. Nothing was sent there. If that address is right, enter it for this server."
            ),
            Self::NotReached { why } => format!("{server} can't be reached: {why}."),
            Self::ConnectionBroke => format!("The connection to {server} broke."),
            Self::NotProved => format!(
                "{server} couldn't prove that it is the address you entered, so no key was sent."
            ),
            Self::Busy { retry_after } => match retry_after {
                Some(after) => {
                    format!("{server} has too many requests and says to try again after {after}.")
                }
                None => format!("{server} has too many requests now."),
            },
            Self::ServerError { status } => {
                format!("{server} failed with the HTTP status {status}.")
            }
            Self::NotAToolServer => format!("{server} doesn't answer like an MCP server."),
            Self::TooOld { theirs, ours } if theirs.is_empty() => format!(
                "{server} uses a version of MCP that svapna doesn't know. svapna knows {}.",
                ours.join(", ")
            ),
            Self::TooOld { theirs, ours } => format!(
                "{server} and svapna share no version of MCP: it knows {}, svapna knows {}.",
                theirs.join(", "),
                ours.join(", ")
            ),
            Self::TooLarge { limit_mb } => {
                format!("{server} sent more than {limit_mb} MB in one message.")
            }
            Self::ListTooLong => {
                format!("{server} lists more tools than svapna takes, or its list never ends.")
            }
            Self::UnknownTool { tool } => format!("{server} has no tool \"{tool}\"."),
            Self::AsksInTheMiddle => format!(
                "{server} asked something in the middle of the call, or started a long job. svapna can't do either yet."
            ),
            Self::ServerSaid { .. } => format!("{server} answered with an error."),
            Self::Stopped => "Stopped.".to_owned(),
            Self::NotAllowed => format!("{server} wasn't started, because you said no."),
        }
    }

    /// The server's own words, which are outside content.
    #[must_use]
    pub fn server_text(&self) -> Option<&str> {
        match self {
            Self::StartFailed { text, .. }
            | Self::EndedByItself { text, .. }
            | Self::ServerSaid { text } => Some(text.as_str()).filter(|t| !t.is_empty()),
            Self::MovedTo { address } => Some(address),
            _ => None,
        }
    }

    /// Whether a call that failed this way after it was handed over surely did nothing, or was answered (C2).
    #[must_use]
    pub const fn settles_the_call(&self) -> bool {
        matches!(
            self,
            Self::WrongKey
                | Self::NeedsSignIn
                | Self::SignInAgain
                | Self::NeedsMoreRights
                | Self::NotPermitted
                | Self::SignInNotReached
                | Self::NotReached { .. }
                | Self::NotProved
                | Self::Busy { .. }
                | Self::ServerSaid { .. }
        )
    }
}

impl From<ToolServerError> for Fault {
    fn from(e: ToolServerError) -> Self {
        match e {
            ToolServerError::EnterKeyAgain(field) => Self::EnterKeyAgain { field },
            ToolServerError::KeyUnavailable => Self::KeyUnavailable,
            ToolServerError::Unreadable | ToolServerError::Store(_) => Self::ListUnreadable,
            _ => Self::OffOrGone,
        }
    }
}

/// A server's own words without control characters, cut at the front (`last`) or the end.
#[must_use]
pub fn server_words(text: &str, last: bool) -> String {
    let clean = without_escapes(text);
    let clean = clean.trim();
    let count = clean.chars().count();
    if count <= MAX_SERVER_TEXT_CHARS {
        return clean.to_owned();
    }
    if last {
        clean.chars().skip(count - MAX_SERVER_TEXT_CHARS).collect()
    } else {
        clean.chars().take(MAX_SERVER_TEXT_CHARS).collect()
    }
}

/// Drops terminal escape sequences whole, then every other control character but tab and line feed.
pub(crate) fn without_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next_if_eq(&'[').is_some() {
                while chars.next_if(|c| !('@'..='~').contains(c)).is_some() {}
                chars.next();
            } else {
                chars.next();
            }
        } else if !c.is_control() || matches!(c, '\n' | '\t') {
            out.push(c);
        }
    }
    out
}
