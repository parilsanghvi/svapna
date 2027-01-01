//! What can go wrong with a sign-in itself (V2.6 MCP6 part 8), for the server's page only.

use svapna_protocol::{ToolServerSignInFault, ToolServerSignInFaultKind as Kind};

/// Which of svapna's checks failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsafe {
    /// An address without `https`, or with more in it than an address.
    Http,
    /// No `S256`.
    Pkce,
    /// The service's details name another one.
    Resource,
    /// Another issuer.
    Issuer,
    /// An address in a private network.
    Private,
}

impl Unsafe {
    const fn why(self) -> &'static str {
        match self {
            Self::Http => "the sign-in page isn't encrypted",
            Self::Pkce => "the service doesn't protect the browser's answer",
            Self::Resource => "the service's description names another server",
            Self::Issuer => "the answer came from somewhere else than the sign-in page",
            Self::Private => "it leads into a private network",
        }
    }
}

/// Why a sign-in failed; `host` is that of the sign-in page, `text` the service's own words, already blanked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInFault {
    NoSignIn,
    NoRegistration { text: Option<String> },
    Unsafe(Unsafe),
    NotReached { host: String },
    AsksTooMuch { host: String },
    Denied { host: String, text: Option<String> },
    TimedOut { minutes: u64 },
    Failed { host: String, text: Option<String> },
    NoPort,
    NotStored,
    Changed,
}

impl SignInFault {
    const fn kind(&self) -> Kind {
        match self {
            Self::NoSignIn => Kind::NoSignIn,
            Self::NoRegistration { .. } => Kind::NoRegistration,
            Self::Unsafe(_) => Kind::UnsafeSignIn,
            Self::NotReached { .. } => Kind::SignInServerNotReached,
            Self::AsksTooMuch { .. } => Kind::AsksTooMuch,
            Self::Denied { .. } => Kind::SignInDenied,
            Self::TimedOut { .. } => Kind::SignInTimedOut,
            Self::Failed { .. } | Self::NoPort => Kind::SignInFailed,
            Self::NotStored => Kind::SignInNotStored,
            Self::Changed => Kind::SignInChanged,
        }
    }

    fn sentence(&self, server: &str) -> String {
        match self {
            Self::NoSignIn => {
                format!("{server} offers no sign-in in the browser. Press Edit and enter a key.")
            }
            Self::NoRegistration { .. } => format!(
                "{server} only lets in apps it knows, and svapna isn't one of them. If it can give you a key, press Edit and enter it."
            ),
            Self::Unsafe(what) => format!(
                "svapna stopped the sign-in, because {}. Only the service can repair this.",
                what.why()
            ),
            Self::NotReached { host } => {
                format!("{host} can't be reached. Check your internet connection.")
            }
            Self::AsksTooMuch { host } => format!(
                "{host} refused part of what svapna asked for. Press Sign in once more, and svapna asks for less."
            ),
            Self::Denied { host, .. } => {
                format!("The sign-in was refused or cancelled at {host}.")
            }
            Self::TimedOut { minutes } => {
                format!("Nothing came back from the browser within {minutes} minutes.")
            }
            Self::Failed { host, .. } => {
                format!("{host} sent an answer that svapna can't use.")
            }
            Self::NoPort => {
                "svapna found no free port on this PC for the browser's answer.".to_owned()
            }
            Self::NotStored => {
                "svapna couldn't save the sign-in in Windows Credential Manager.".to_owned()
            }
            Self::Changed => "The server was changed during the sign-in.".to_owned(),
        }
    }

    fn text(&self) -> Option<&String> {
        match self {
            Self::NoRegistration { text }
            | Self::Denied { text, .. }
            | Self::Failed { text, .. } => text.as_ref(),
            _ => None,
        }
    }

    /// As a window gets it; `server` is the name the user typed.
    pub fn view(&self, server: &str) -> ToolServerSignInFault {
        ToolServerSignInFault {
            kind: self.kind(),
            text: self.sentence(server),
            server_text: self.text().cloned(),
        }
    }
}
