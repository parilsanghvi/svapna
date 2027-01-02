//! One server as the list has it (MCP1 L1): its fields, its hash and the values it keeps in the key store.

use std::fmt::Write as _;

use serde::Serialize;
use sha2::{Digest, Sha256};
use svapna_protocol::{
    ToolServerArg, ToolServerEnv, ToolServerKept, ToolServerKeyState, ToolServerSetup,
    ToolServerView,
};

use crate::check;
use crate::signin::Places;

/// The SHA-256 of `bytes` in lowercase hex.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

/// One argument, environment value or header: in plain, or the id of a kept one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Arg {
    Text(String),
    Kept(String),
}

impl Arg {
    fn kept(&self) -> Option<&str> {
        match self {
            Self::Kept(id) => Some(id),
            Self::Text(_) => None,
        }
    }
}

/// What a server is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Setup {
    Service {
        address: String,
        hides_path: bool,
        rest: Option<String>,
        header: String,
        key: Option<String>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        headers: Vec<(String, Arg)>,
        #[serde(skip_serializing_if = "Option::is_none")]
        sign_in: Option<Places>,
    },
    Program {
        command: String,
        args: Vec<Arg>,
        env: Vec<(String, Arg)>,
    },
}

/// A server of the list; it names kept values by id only (L2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub project: String,
    pub all_projects: bool,
    #[serde(skip)]
    pub on: bool,
    pub created_at: String,
    pub setup: Setup,
}

/// Where a kept value belongs (K2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place<'a> {
    Key,
    Rest,
    Header(&'a str),
    Argument,
    Env(&'a str),
    SignIn,
}

impl Server {
    /// The hash of everything but the switch: an edit's `base`, and part of the fingerprint (R5).
    pub fn hash(&self) -> String {
        sha256_hex(&serde_json::to_vec(self).unwrap_or_default())
    }

    /// Whether the project has this server.
    pub fn shows_in(&self, project: &str) -> bool {
        self.all_projects || self.project == project
    }

    /// Whether some project would show both under one name (C1).
    pub fn clashes_with(&self, other: &Self) -> bool {
        self.id != other.id
            && self.name.to_lowercase() == other.name.to_lowercase()
            && (self.all_projects || other.all_projects || self.project == other.project)
    }

    /// Whether an `Authorization` header was entered, which leaves no room for a sign-in (V2.6 MCP6 K2).
    pub fn has_authorization(&self) -> bool {
        match &self.setup {
            Setup::Service {
                header,
                key,
                headers,
                ..
            } => {
                let key = key.iter().map(|_| header);
                let mut names = key.chain(headers.iter().map(|(name, _)| name));
                names.any(|name| check::is_authorization(name))
            }
            Setup::Program { .. } => false,
        }
    }

    /// Where its sign-in is kept.
    pub const fn sign_in(&self) -> Option<&Places> {
        match &self.setup {
            Setup::Service { sign_in, .. } => sign_in.as_ref(),
            Setup::Program { .. } => None,
        }
    }

    /// The same server with another sign-in, or none.
    pub fn with_sign_in(mut self, places: Option<Places>) -> Self {
        if let Setup::Service { sign_in, .. } = &mut self.setup {
            *sign_in = places;
        }
        self
    }

    /// The kept values it names, with their places.
    pub fn kept(&self) -> Vec<(&str, Place<'_>)> {
        match &self.setup {
            Setup::Service {
                rest,
                key,
                headers,
                sign_in,
                ..
            } => {
                let rest = rest.iter().map(|id| (id.as_str(), Place::Rest));
                let key = key.iter().map(|id| (id.as_str(), Place::Key));
                let headers = headers
                    .iter()
                    .filter_map(|(name, value)| Some((value.kept()?, Place::Header(name))));
                let sign_in = sign_in.iter().flat_map(Places::both);
                let sign_in = sign_in.map(|id| (id, Place::SignIn));
                rest.chain(key).chain(headers).chain(sign_in).collect()
            }
            Setup::Program { args, env, .. } => {
                let args = args
                    .iter()
                    .filter_map(|arg| Some((arg.kept()?, Place::Argument)));
                let env = env
                    .iter()
                    .filter_map(|(name, value)| Some((value.kept()?, Place::Env(name))));
                args.chain(env).collect()
            }
        }
    }

    /// The name that a kept value goes by: its variable's or header's, or the argument before it; empty when it has none.
    pub(crate) fn name_of<'a>(&'a self, value: &str, place: Place<'a>) -> &'a str {
        let before = match (&self.setup, place) {
            (_, Place::Env(name) | Place::Header(name)) => return name,
            (Setup::Program { args, .. }, Place::Argument) => {
                let mut pairs = args.windows(2);
                pairs.find_map(|pair| (pair[1].kept() == Some(value)).then_some(&pair[0]))
            }
            _ => None,
        };
        match before {
            Some(Arg::Text(name)) => name,
            _ => "",
        }
    }

    /// What a value of this server is for, as a hash: its kind, address and place (K2, K4).
    pub fn purpose(&self, place: Place<'_>) -> String {
        let of = match &self.setup {
            Setup::Service { address, .. } => format!("service\n{}", check::origin(address)),
            Setup::Program { .. } => "program".to_owned(),
        };
        let place = match place {
            Place::Key => "header".to_owned(),
            Place::Rest => "addressRest".to_owned(),
            Place::Header(name) => format!("header\n{}", name.to_lowercase()),
            Place::Argument => "argument".to_owned(),
            Place::Env(name) => format!("env\n{}", name.to_uppercase()),
            Place::SignIn => "signIn".to_owned(),
        };
        sha256_hex(format!("{of}\n{place}").as_bytes())
    }

    /// The server as a window sees it; `state` says what to show for a kept value.
    pub fn view(
        &self,
        state: impl Fn(&str, Place<'_>) -> Option<ToolServerKeyState>,
    ) -> ToolServerView {
        let kept = |id: &String, place: Place<'_>| ToolServerKept {
            value_id: id.clone(),
            state: state(id, place),
        };
        let shown = |arg: &Arg, place: Place<'_>| match arg {
            Arg::Text(text) => ToolServerArg::Text(text.clone()),
            Arg::Kept(id) => ToolServerArg::Kept(kept(id, place)),
        };
        let setup = match &self.setup {
            Setup::Service {
                address,
                hides_path,
                rest,
                header,
                key,
                headers,
                ..
            } => ToolServerSetup::Service {
                address: address.clone(),
                address_secret: *hides_path,
                address_rest: rest.as_ref().map(|id| kept(id, Place::Rest)),
                header: header.clone(),
                key: key.as_ref().map(|id| kept(id, Place::Key)),
                headers: headers
                    .iter()
                    .map(|(name, value)| ToolServerEnv {
                        name: name.clone(),
                        value: shown(value, Place::Header(name)),
                    })
                    .collect(),
            },
            Setup::Program { command, args, env } => ToolServerSetup::Program {
                command: command.clone(),
                args: args.iter().map(|arg| shown(arg, Place::Argument)).collect(),
                env: env
                    .iter()
                    .map(|(name, value)| ToolServerEnv {
                        name: name.clone(),
                        value: shown(value, Place::Env(name)),
                    })
                    .collect(),
            },
        };
        ToolServerView {
            server_id: self.id.clone(),
            hash: self.hash(),
            name: self.name.clone(),
            project_id: self.project.clone(),
            project_folder: None,
            all_projects: self.all_projects,
            on: self.on,
            created_at: self.created_at.clone(),
            setup,
            connection: None,
            sign_in: None,
        }
    }
}
