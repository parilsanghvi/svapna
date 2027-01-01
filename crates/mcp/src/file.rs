//! The list file's text (MCP1 L1 to L4): read with every check, or refused as a whole, and changed without touching what the user wrote.

use svapna_protocol::{ToolServerProblem as Problem, ToolServersFault as Fault};
use svapna_store::{is_lowercase_uuid, restore_line_endings};
use toml_edit::{
    Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value as Toml,
};

use crate::check;
use crate::server::{Arg, Server, Setup};
use crate::signin::Places;

const LIST_VERSION: i64 = 1;
const BOM: &str = "\u{feff}";

/// The most servers of a list (L4).
pub const MAX_SERVERS: usize = 100;

/// The largest list file (L4).
pub const MAX_LIST_BYTES: usize = 1024 * 1024;

/// A list without a server.
pub const EMPTY_LIST: &str = "v = 1\n";

type Read<T> = Result<T, Fault>;

fn text_at<'a>(t: &'a dyn TableLike, key: &str) -> Read<&'a str> {
    t.get(key).and_then(Item::as_str).ok_or(Fault::BadEntry)
}

fn flag_at(t: &dyn TableLike, key: &str) -> Read<bool> {
    t.get(key).and_then(Item::as_bool).ok_or(Fault::BadEntry)
}

fn id_of(text: &str) -> Read<String> {
    is_lowercase_uuid(text)
        .then(|| text.to_owned())
        .ok_or(Fault::BadEntry)
}

fn optional_id(t: &dyn TableLike, key: &str) -> Read<Option<String>> {
    match t.get(key) {
        None => Ok(None),
        Some(_) => id_of(text_at(t, key)?).map(Some),
    }
}

fn passed<T>(checked: check::Checked<T>) -> Read<T> {
    checked.map_err(|_| Fault::BadEntry)
}

fn unchanged(checked: check::Checked<String>, text: &str) -> Read<String> {
    passed(checked).and_then(|c| {
        if c == text {
            Ok(c)
        } else {
            Err(Fault::BadEntry)
        }
    })
}

fn service_of(t: &dyn TableLike) -> Read<Setup> {
    let hides_path = match t.get("addressSecret") {
        None => false,
        Some(_) => flag_at(t, "addressSecret")?,
    };
    let header = match t.get("header") {
        None => check::DEFAULT_HEADER,
        Some(_) => text_at(t, "header")?,
    };
    Ok(Setup::Service {
        address: passed(check::shown_address(text_at(t, "address")?, hides_path))?,
        hides_path,
        rest: optional_id(t, "addressRest")?,
        header: unchanged(check::header(header), header)?,
        key: optional_id(t, "key")?,
        headers: headers_of(t, header)?,
        sign_in: sign_in_of(t)?,
    })
}

/// The two places of a sign-in (V2.6 MCP6 K1).
fn sign_in_of(t: &dyn TableLike) -> Read<Option<Places>> {
    let Some(item) = t.get("signIn") else {
        return Ok(None);
    };
    let places = item.as_table_like().ok_or(Fault::BadEntry)?;
    Ok(Some(Places {
        first: id_of(text_at(places, "first")?)?,
        second: id_of(text_at(places, "second")?)?,
    }))
}

/// Whether a sign-in may stand in this entry (V2.6 MCP6 K2).
fn has_room_for_sign_in(server: &Server) -> bool {
    let kept = server.kept();
    let is_used_once = |id: &str| kept.iter().filter(|(one, _)| *one == id).count() == 1;
    server.sign_in().is_none_or(|places| {
        !server.has_authorization() && places.both().into_iter().all(is_used_once)
    })
}

/// Text that passes `check`, or a ticked one's id.
fn arg_of(value: &Toml, check: fn(&str) -> check::Checked<()>) -> Read<Arg> {
    if let Some(text) = value.as_str() {
        passed(check(text))?;
        return Ok(Arg::Text(text.to_owned()));
    }
    let id = value
        .as_inline_table()
        .and_then(|t| t.get("secret"))
        .and_then(Toml::as_str)
        .ok_or(Fault::BadEntry)?;
    id_of(id).map(Arg::Kept)
}

fn headers_of(t: &dyn TableLike, key_header: &str) -> Read<Vec<(String, Arg)>> {
    let Some(item) = t.get("headers") else {
        return Ok(Vec::new());
    };
    let mut headers: Vec<(String, Arg)> = Vec::new();
    for (name, value) in item.as_table_like().ok_or(Fault::BadEntry)?.iter() {
        let name = unchanged(check::header(name), name)?;
        let is_there = name.eq_ignore_ascii_case(key_header)
            || headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name));
        if is_there || headers.len() == check::MAX_HEADERS {
            return Err(Fault::BadEntry);
        }
        let value = arg_of(value.as_value().ok_or(Fault::BadEntry)?, |text| {
            let is_same = check::header_text(text)? == text;
            is_same.then_some(()).ok_or(Problem::BadCharacter)
        })?;
        headers.push((name, value));
    }
    Ok(headers)
}

fn env_of(t: &dyn TableLike) -> Read<Vec<(String, Arg)>> {
    let Some(item) = t.get("env") else {
        return Ok(Vec::new());
    };
    let mut env: Vec<(String, Arg)> = Vec::new();
    for (name, value) in item.as_table_like().ok_or(Fault::BadEntry)?.iter() {
        passed(check::env_name(name))?;
        if env.iter().any(|(n, _)| same_env_name(n, name)) {
            return Err(Fault::BadEntry);
        }
        let value = value.as_value().ok_or(Fault::BadEntry)?;
        env.push((name.to_owned(), arg_of(value, check::env_value)?));
    }
    Ok(env)
}

/// Whether Windows takes both for one environment variable.
pub fn same_env_name(a: &str, b: &str) -> bool {
    a.to_uppercase() == b.to_uppercase()
}

fn program_of(t: &dyn TableLike) -> Read<Setup> {
    let command = text_at(t, "command")?;
    let args = match t.get("args") {
        None => Vec::new(),
        Some(item) => item
            .as_array()
            .ok_or(Fault::BadEntry)?
            .iter()
            .map(|value| arg_of(value, check::argument))
            .collect::<Read<_>>()?,
    };
    let env = env_of(t)?;
    if args.len() > check::MAX_ARGS || env.len() > check::MAX_ENV {
        return Err(Fault::BadEntry);
    }
    Ok(Setup::Program {
        command: unchanged(check::command(command), command)?,
        args,
        env,
    })
}

fn server_of(t: &Table) -> Read<Server> {
    let name = text_at(t, "name")?;
    let server = Server {
        id: id_of(text_at(t, "id")?)?,
        name: unchanged(check::name(name), name)?,
        project: id_of(text_at(t, "project")?)?,
        all_projects: flag_at(t, "allProjects")?,
        on: flag_at(t, "on")?,
        created_at: text_at(t, "createdAt")?.to_owned(),
        setup: match text_at(t, "kind")? {
            "service" => service_of(t)?,
            "program" if t.get("signIn").is_none() => program_of(t)?,
            _ => return Err(Fault::BadEntry),
        },
    };
    if !has_room_for_sign_in(&server) {
        return Err(Fault::BadEntry);
    }
    Ok(server)
}

/// The servers of a list's text, or why it can't be used at all (L3, L3a).
pub fn parse(text: &str) -> Read<Vec<Server>> {
    if text.len() > MAX_LIST_BYTES {
        return Err(Fault::TooLarge);
    }
    let text = text.strip_prefix(BOM).unwrap_or(text);
    if text.trim().is_empty() {
        return Err(Fault::Empty);
    }
    let doc: DocumentMut = text.parse().map_err(|_| Fault::NotToml)?;
    if doc.get("v").and_then(Item::as_integer) != Some(LIST_VERSION) {
        return Err(Fault::OtherVersion);
    }
    let tables = match doc.get("server") {
        None => return Ok(Vec::new()),
        Some(item) => item.as_array_of_tables().ok_or(Fault::BadEntry)?,
    };
    if tables.len() > MAX_SERVERS {
        return Err(Fault::TooLarge);
    }
    let mut servers: Vec<Server> = Vec::with_capacity(tables.len());
    for table in tables {
        let server = server_of(table)?;
        if servers
            .iter()
            .any(|s| s.id == server.id || s.clashes_with(&server))
        {
            return Err(Fault::BadEntry);
        }
        servers.push(server);
    }
    Ok(servers)
}

/// A list's text with its tables changed, everything else kept to the byte; `None` when `change` gives up.
fn edited(text: &str, change: impl FnOnce(&mut ArrayOfTables) -> Option<()>) -> Option<String> {
    let (bom, body) = match text.strip_prefix(BOM) {
        Some(body) => (BOM, body),
        None => ("", text),
    };
    let mut doc: DocumentMut = body.replace("\r\n", "\n").parse().ok()?;
    let tables = doc
        .entry("server")
        .or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new()))
        .as_array_of_tables_mut()?;
    change(tables)?;
    let body = restore_line_endings(body, &doc.to_string());
    Some(format!("{bom}{body}"))
}

fn place_of(tables: &ArrayOfTables, id: &str) -> Option<usize> {
    tables
        .iter()
        .position(|t| t.get("id").and_then(Item::as_str) == Some(id))
}

/// Puts a value in its field with the comment that stood beside the old one; an equal one stays as it was written.
fn put(table: &mut Table, key: &str, mut value: Toml) {
    if let Some(Item::Value(old)) = table.get(key) {
        let is_same = match (old, &value) {
            (Toml::String(a), Toml::String(b)) => a.value() == b.value(),
            (Toml::Boolean(a), Toml::Boolean(b)) => a.value() == b.value(),
            _ => false,
        };
        if is_same {
            return;
        }
        *value.decor_mut() = old.decor().clone();
    }
    table.insert(key, Item::Value(value));
}

fn put_optional(table: &mut Table, key: &str, id: Option<&String>) {
    match id {
        Some(id) => put(table, key, id.as_str().into()),
        None => {
            table.remove(key);
        }
    }
}

/// Text on one line: a line break inside it is written as an escape, so the file's own line ends never change it.
fn text_value(text: &str) -> Toml {
    let one_line = text.contains(['\n', '\r']).then(|| {
        // JSON's escapes are TOML's; only DEL stays bare in JSON.
        let escaped = serde_json::Value::from(text).to_string();
        escaped.replace('\u{7f}', "\\u007f").parse().ok()
    });
    one_line.flatten().unwrap_or_else(|| text.into())
}

fn arg_value(arg: &Arg) -> Toml {
    match arg {
        Arg::Text(text) => text_value(text),
        Arg::Kept(id) => {
            let mut kept = InlineTable::new();
            kept.insert("secret", id.as_str().into());
            Toml::InlineTable(kept)
        }
    }
}

fn args_value(args: &[Arg]) -> Toml {
    let mut array = Array::new();
    for arg in args {
        array.push(arg_value(arg));
    }
    Toml::Array(array)
}

fn named_values(env: &[(String, Arg)]) -> Toml {
    let mut table = InlineTable::new();
    for (name, value) in env {
        table.insert(name, arg_value(value));
    }
    Toml::InlineTable(table)
}

fn places_value(places: &Places) -> Toml {
    let mut table = InlineTable::new();
    table.insert("first", places.first.as_str().into());
    table.insert("second", places.second.as_str().into());
    Toml::InlineTable(table)
}

/// Writes a server's fields into its table; `old` is what the table holds now.
fn fill(table: &mut Table, server: &Server, old: Option<&Server>) {
    put(table, "id", server.id.as_str().into());
    put(table, "name", server.name.as_str().into());
    put(table, "project", server.project.as_str().into());
    put(table, "allProjects", server.all_projects.into());
    put(table, "on", server.on.into());
    match &server.setup {
        Setup::Service {
            address,
            hides_path,
            rest,
            header,
            key,
            headers,
            sign_in,
        } => {
            put(table, "kind", "service".into());
            put(table, "address", address.as_str().into());
            put(table, "addressSecret", (*hides_path).into());
            put_optional(table, "addressRest", rest.as_ref());
            put(table, "header", header.as_str().into());
            put_optional(table, "key", key.as_ref());
            let old_headers = match old.map(|o| &o.setup) {
                Some(Setup::Service { headers, .. }) => headers.as_slice(),
                _ => &[],
            };
            if headers.is_empty() {
                table.remove("headers");
            } else if old_headers != headers.as_slice() {
                put(table, "headers", named_values(headers));
            }
            match sign_in {
                None => {
                    table.remove("signIn");
                }
                Some(_) if old.and_then(Server::sign_in) == sign_in.as_ref() => {}
                Some(places) => put(table, "signIn", places_value(places)),
            }
        }
        Setup::Program { command, args, env } => {
            put(table, "kind", "program".into());
            put(table, "command", command.as_str().into());
            let (old_args, old_env) = match old.map(|o| &o.setup) {
                Some(Setup::Program { args, env, .. }) => (Some(args), Some(env)),
                _ => (None, None),
            };
            if old_args != Some(args) {
                put(table, "args", args_value(args));
            }
            if old_env != Some(env) {
                put(table, "env", named_values(env));
            }
        }
    }
    put(table, "createdAt", server.created_at.as_str().into());
}

/// The text with one more server at its end.
pub fn with_added(text: &str, server: &Server) -> Option<String> {
    edited(text, |tables| {
        let mut table = Table::new();
        fill(&mut table, server, None);
        tables.push(table);
        Some(())
    })
}

/// The text with `server` in place of `old`, which has the same id.
pub fn with_replaced(text: &str, server: &Server, old: &Server) -> Option<String> {
    edited(text, |tables| {
        let at = place_of(tables, &server.id)?;
        fill(tables.get_mut(at)?, server, Some(old));
        Some(())
    })
}

/// The text with a server's switch set, its other fields as they are there.
pub fn with_switch(text: &str, id: &str, on: bool) -> Option<String> {
    edited(text, |tables| {
        let at = place_of(tables, id)?;
        put(tables.get_mut(at)?, "on", on.into());
        Some(())
    })
}

/// The text with a server's sign-in taken away, its other fields as they are there.
pub fn without_sign_in(text: &str, id: &str) -> Option<String> {
    edited(text, |tables| {
        let at = place_of(tables, id)?;
        tables.get_mut(at)?.remove("signIn");
        Some(())
    })
}

/// The text without a server.
pub fn without(text: &str, id: &str) -> Option<String> {
    edited(text, |tables| {
        let at = place_of(tables, id)?;
        tables.remove(at);
        Some(())
    })
}
