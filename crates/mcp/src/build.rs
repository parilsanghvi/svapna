//! A server as sent, turned into one for the list (MCP1 C, K6): what is new gets an id, what is kept must still belong.

use svapna_protocol::{
    NewToolServer, NewToolServerArg, NewToolServerEnv, NewToolServerSetup, Secret,
    ToolServerProblem as Problem, ToolServerSecret,
};

use crate::book::ToolServerError;
use crate::check::{self, Refused};
use crate::file::same_env_name;
use crate::server::{Arg, Server, Setup};

/// A value entered now, with the id it gets.
pub struct NewValue {
    pub id: String,
    pub value: Secret,
}

/// What stays of a server through an edit; all new for an add.
pub struct Origin<'a> {
    pub id: String,
    pub project: String,
    pub created_at: String,
    pub on: bool,
    pub old: Option<&'a Server>,
}

type Built<T> = Result<T, ToolServerError>;

fn refused(field: impl Into<String>, problem: Problem) -> ToolServerError {
    ToolServerError::Refused(Refused::new(field, problem))
}

fn enter_again(field: &str) -> ToolServerError {
    ToolServerError::EnterKeyAgain(field.to_owned())
}

pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// The entered values of a server being built.
#[derive(Default)]
struct Entered(Vec<NewValue>);

impl Entered {
    fn keep(&mut self, value: String) -> String {
        let id = new_id();
        self.0.push(NewValue {
            id: id.clone(),
            value: Secret::new(value),
        });
        id
    }
}

fn name_of(sent: &NewToolServer, old: Option<&Server>) -> Built<String> {
    let name = check::name(&sent.name).map_err(|p| refused("name", p))?;
    let is_confirmed = sent.confirm_name || old.is_some_and(|o| o.name == name);
    match check::mixed_letters(&name) {
        Some(letters) if !is_confirmed => Err(ToolServerError::Refused(Refused {
            letters: Some(letters),
            ..Refused::new("name", Problem::MixedLetters)
        })),
        _ => Ok(name),
    }
}

/// The parts of a service as it was before an edit.
struct OldService<'a> {
    address: &'a str,
    hides_path: bool,
    rest: Option<&'a String>,
    key: Option<&'a String>,
    headers: &'a [(String, Arg)],
}

fn old_service(old: Option<&Server>) -> Option<OldService<'_>> {
    match old.map(|o| &o.setup) {
        Some(Setup::Service {
            address,
            hides_path,
            rest,
            key,
            headers,
            ..
        }) => Some(OldService {
            address,
            hides_path: *hides_path,
            rest: rest.as_ref(),
            key: key.as_ref(),
            headers,
        }),
        _ => None,
    }
}

/// The service's fields as sent.
struct SentService<'a> {
    address: &'a Secret,
    hides_path: bool,
    keep_rest: Option<&'a String>,
    header: &'a str,
    key: Option<&'a ToolServerSecret>,
    headers: &'a [NewToolServerEnv],
}

fn service(sent: &SentService<'_>, old: Option<&Server>, entered: &mut Entered) -> Built<Setup> {
    let header = check::header(sent.header).map_err(|p| refused("header", p))?;
    let address = check::address(sent.address.expose(), sent.hides_path)
        .map_err(|p| refused("address", p))?;
    let old = old_service(old);
    let is_same_place = old
        .as_ref()
        .is_some_and(|o| check::origin(o.address) == check::origin(&address.shown));
    let key = match sent.key {
        None => None,
        Some(ToolServerSecret::Keep(id)) => {
            let stays = is_same_place && old.as_ref().is_some_and(|o| o.key == Some(id));
            Some(
                stays
                    .then(|| id.clone())
                    .ok_or_else(|| enter_again("key"))?,
            )
        }
        Some(ToolServerSecret::Value(key)) => {
            let key = check::key(&header, key.expose()).map_err(|p| refused("key", p))?;
            Some(entered.keep(key))
        }
    };
    let old_headers = old
        .as_ref()
        .filter(|_| is_same_place)
        .map_or(&[][..], |o| o.headers);
    let headers = further_headers(sent.headers, &header, old_headers, entered)?;
    let rest = match sent.keep_rest {
        None => address.rest.map(|rest| entered.keep(rest)),
        Some(id) => {
            let stays = is_same_place
                && old.is_some_and(|o| o.rest == Some(id) && o.hides_path == sent.hides_path);
            if !stays {
                return Err(enter_again("address"));
            }
            if address.rest.is_some() {
                return Err(refused("address", Problem::QueryWithKeep));
            }
            Some(id.clone())
        }
    };
    Ok(Setup::Service {
        address: address.shown,
        hides_path: sent.hides_path,
        rest,
        header,
        key,
        headers,
        // Whether the old one stays is the list's matter (V2.6 MCP6 O3).
        sign_in: None,
    })
}

/// The headers beside the key's own (C3a).
fn further_headers(
    sent: &[NewToolServerEnv],
    key_header: &str,
    old: &[(String, Arg)],
    entered: &mut Entered,
) -> Built<Vec<(String, Arg)>> {
    if sent.len() > check::MAX_HEADERS {
        return Err(refused("headers", Problem::TooMany));
    }
    let mut headers: Vec<(String, Arg)> = Vec::with_capacity(sent.len());
    for one in sent {
        let name = check::header(&one.name).map_err(|p| refused("headers", p))?;
        let field = format!("headers.{name}");
        let is_there = name.eq_ignore_ascii_case(key_header)
            || headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name));
        if is_there {
            return Err(refused(field, Problem::Twice));
        }
        let old = old
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(&name))
            .map(|(_, value)| value);
        let value = named_value(&one.value, &field, old, entered, check::header_text)?;
        headers.push((name, value));
    }
    Ok(headers)
}

fn argument(
    sent: &NewToolServerArg,
    field: &str,
    old: &[Arg],
    entered: &mut Entered,
) -> Built<Arg> {
    let checked = |text: &str| check::argument(text).map_err(|p| refused(field, p));
    match sent {
        NewToolServerArg::Text(text) => {
            checked(text)?;
            Ok(Arg::Text(text.clone()))
        }
        NewToolServerArg::Secret(ToolServerSecret::Keep(id)) => {
            let kept = Arg::Kept(id.clone());
            old.contains(&kept)
                .then_some(kept)
                .ok_or_else(|| enter_again(field))
        }
        NewToolServerArg::Secret(ToolServerSecret::Value(value)) => {
            if value.expose().is_empty() {
                return Err(refused(field, Problem::Empty));
            }
            checked(value.expose())?;
            Ok(Arg::Kept(entered.keep(value.expose().to_owned())))
        }
    }
}

/// The value of an environment variable or a header; `old` is what stood under its name.
fn named_value(
    sent: &NewToolServerArg,
    field: &str,
    old: Option<&Arg>,
    entered: &mut Entered,
    check: fn(&str) -> check::Checked<String>,
) -> Built<Arg> {
    let checked = |text: &str| check(text).map_err(|p| refused(field, p));
    match sent {
        NewToolServerArg::Text(text) => Ok(Arg::Text(checked(text)?)),
        NewToolServerArg::Secret(ToolServerSecret::Keep(id)) => {
            let kept = Arg::Kept(id.clone());
            (old == Some(&kept))
                .then_some(kept)
                .ok_or_else(|| enter_again(field))
        }
        NewToolServerArg::Secret(ToolServerSecret::Value(value)) => {
            if value.expose().is_empty() {
                return Err(refused(field, Problem::Empty));
            }
            Ok(Arg::Kept(entered.keep(checked(value.expose())?)))
        }
    }
}

fn program(
    command: &str,
    args: &[NewToolServerArg],
    env: &[NewToolServerEnv],
    old: Option<&Server>,
    entered: &mut Entered,
) -> Built<Setup> {
    let command = check::command(command).map_err(|p| refused("command", p))?;
    if args.len() > check::MAX_ARGS {
        return Err(refused("args", Problem::TooMany));
    }
    if env.len() > check::MAX_ENV {
        return Err(refused("env", Problem::TooMany));
    }
    let (old_args, old_env) = match old.map(|o| &o.setup) {
        Some(Setup::Program { args, env, .. }) => (args.as_slice(), env.as_slice()),
        _ => (&[][..], &[][..]),
    };
    let args = args
        .iter()
        .enumerate()
        .map(|(i, arg)| argument(arg, &format!("args.{i}"), old_args, entered))
        .collect::<Built<Vec<_>>>()?;
    let mut values: Vec<(String, Arg)> = Vec::with_capacity(env.len());
    for value in env {
        check::env_name(&value.name).map_err(|p| refused("env", p))?;
        let field = format!("env.{}", value.name);
        if values.iter().any(|(n, _)| same_env_name(n, &value.name)) {
            return Err(refused(field, Problem::Twice));
        }
        let old = old_env
            .iter()
            .find(|(n, _)| same_env_name(n, &value.name))
            .map(|(_, value)| value);
        let built = named_value(&value.value, &field, old, entered, |text| {
            check::env_value(text).map(|()| text.to_owned())
        })?;
        values.push((value.name.clone(), built));
    }
    Ok(Setup::Program {
        command,
        args,
        env: values,
    })
}

fn is_same_kind(sent: &NewToolServerSetup, old: &Server) -> bool {
    matches!(
        (sent, &old.setup),
        (NewToolServerSetup::Service { .. }, Setup::Service { .. })
            | (NewToolServerSetup::Program { .. }, Setup::Program { .. })
    )
}

/// The server for the list, and the values to keep for it; nothing is written.
pub fn server(sent: &NewToolServer, origin: Origin<'_>) -> Built<(Server, Vec<NewValue>)> {
    if origin
        .old
        .is_some_and(|old| !is_same_kind(&sent.setup, old))
    {
        return Err(refused("kind", Problem::KindChanged));
    }
    let name = name_of(sent, origin.old)?;
    let mut entered = Entered::default();
    let setup = match &sent.setup {
        NewToolServerSetup::Service {
            address,
            address_secret,
            keep_address_rest,
            header,
            key,
            headers,
        } => {
            let sent = SentService {
                address,
                hides_path: *address_secret,
                keep_rest: keep_address_rest.as_ref(),
                header,
                key: key.as_ref(),
                headers,
            };
            service(&sent, origin.old, &mut entered)?
        }
        NewToolServerSetup::Program { command, args, env } => {
            program(command, args, env, origin.old, &mut entered)?
        }
    };
    let server = Server {
        id: origin.id,
        name,
        project: origin.project,
        all_projects: sent.all_projects,
        on: origin.on,
        created_at: origin.created_at,
        setup,
    };
    Ok((server, entered.0))
}
