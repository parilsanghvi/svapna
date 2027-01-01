//! The child's environment (E1 to E4) and the command's redaction list (E3).

use std::ffi::{OsStr, OsString};

use svapna_protocol::Secret;

use super::find::{GitBash, launcher_home, lookup};

/// The keys svapna holds, as the caller read them from the keychain (E2).
#[derive(Debug, Clone, Copy)]
pub enum HeldKeys<'a> {
    /// The keys, possibly none.
    Known(&'a [Secret]),
    /// The keychain could not be read, so the command is not run.
    Unreadable,
}

/// Variables removed by name, compared case-insensitively (E2).
const REMOVED: &[&str] = &[
    "SVAPNA_HOME",
    "BASH_ENV",
    "ENV",
    "SHELLOPTS",
    "BASHOPTS",
    "PS4",
    "BASH_XTRACEFD",
    "BASH_COMPAT",
    "POSIXLY_CORRECT",
    "GLOBIGNORE",
    "CDPATH",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_SHALLOW_FILE",
    "GIT_PREFIX",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_QUARANTINE_PATH",
];

/// Exported bash functions, removed by name prefix (E2).
const REMOVED_PREFIX: &str = "BASH_FUNC_";

/// Names, or name endings, whose values are redacted, with no underscore needed before them (E3).
const SECRET_SUFFIXES: &[&str] = &[
    "API_KEY",
    "APIKEY",
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "ACCESS_KEY",
    "SECRET_KEY",
    "PRIVATE_KEY",
    "CREDENTIALS",
];

/// The shortest value redacted for its name (E3).
const MIN_SECRET_CHARS: usize = 8;

/// The variables added to every child, replacing any of the same name, so git and ssh fail instead of prompting (E4).
const ADDED: &[(&str, &str)] = &[
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GCM_INTERACTIVE", "never"),
    ("GIT_ASKPASS", ""),
    ("SSH_ASKPASS_REQUIRE", "never"),
];

/// One value to redact, and the name its placeholder shows (O4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Redaction {
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) placeholder: String,
}

/// The child's whole environment and the command's redaction list, longest values first.
#[derive(Debug, Clone)]
pub(crate) struct ChildEnv {
    pub(crate) vars: Vec<(OsString, OsString)>,
    pub(crate) redactions: Vec<Redaction>,
}

impl ChildEnv {
    /// Redacts these too, those that are long enough, without taking a variable away.
    pub(crate) fn also_hide(&mut self, values: &[Secret]) {
        for value in values.iter().map(Secret::expose) {
            if value.chars().count() >= MIN_SECRET_CHARS {
                push_unique(&mut self.redactions, value, "tool server key");
            }
        }
        longest_first(&mut self.redactions);
    }
}

fn longest_first(redactions: &mut [Redaction]) {
    redactions.sort_by(|a, b| {
        b.value
            .len()
            .cmp(&a.value.len())
            .then_with(|| a.value.cmp(&b.value))
    });
}

/// Builds the child's environment from the daemon's (E1, E2, E4) and the redaction list (E3).
pub(crate) fn child_env(
    base: impl IntoIterator<Item = (OsString, OsString)>,
    held: &[Secret],
) -> ChildEnv {
    let held: Vec<&str> = held
        .iter()
        .map(Secret::expose)
        .filter(|k| !k.is_empty())
        .collect();
    let mut vars: Vec<(OsString, OsString)> = base
        .into_iter()
        .filter(|(name, value)| {
            let name = name.to_string_lossy();
            let value = value.to_string_lossy();
            !removed_name(&name)
                && !ADDED.iter().any(|(a, _)| name.eq_ignore_ascii_case(a))
                && !held.iter().any(|k| value.contains(k))
        })
        .collect();
    let mut redactions: Vec<Redaction> = Vec::new();
    let mut named: Vec<(String, String)> = vars
        .iter()
        .filter_map(|(name, value)| {
            let name = name.to_string_lossy().into_owned();
            let value = value.to_string_lossy().into_owned();
            (secret_name(&name) && value.chars().count() >= MIN_SECRET_CHARS)
                .then_some((name, value))
        })
        .collect();
    named.sort();
    for key in held {
        push_unique(&mut redactions, key, "svapna key");
    }
    for (name, value) in &named {
        push_unique(&mut redactions, value, name);
    }
    longest_first(&mut redactions);
    vars.extend(
        ADDED
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value))),
    );
    ChildEnv { vars, redactions }
}

/// The environment of an agent process as it is now.
#[must_use]
pub fn environment(held: &[Secret]) -> Vec<(OsString, OsString)> {
    child_env(std::env::vars_os(), held).vars
}

/// A command's redaction list as it is now, each value with its name; no memory may hold one either (E3, M4 SL1).
#[must_use]
pub fn redaction_values(held: &[Secret]) -> Vec<(String, String)> {
    child_env(std::env::vars_os(), held)
        .redactions
        .into_iter()
        .map(|redaction| (redaction.name, redaction.value))
        .collect()
}

fn push_unique(list: &mut Vec<Redaction>, value: &str, name: &str) {
    if !list.iter().any(|r| r.value == value) {
        list.push(Redaction {
            name: name.to_owned(),
            value: value.to_owned(),
            placeholder: format!("[redacted:{name}]"),
        });
    }
}

/// What Git's `bin\bash.exe` launcher would add, since svapna starts bash without it (E1): `MSYSTEM`, `EXEPATH`, `PLINK_PROTOCOL` and `TERM` when unset, `HOME` as the launcher picks it when unset or empty, and its folders at the front of `PATH`. `MSYS` becomes `noglob` for `env.exe` alone; the user's own value, if any, is returned for [`bash_msys`].
pub(crate) fn add_git_bash(
    vars: &mut Vec<(OsString, OsString)>,
    git_bash: &GitBash,
) -> Option<OsString> {
    let user_msys = take(vars, "MSYS");
    set(vars, "MSYSTEM", OsString::from(&git_bash.msystem));
    set(
        vars,
        "EXEPATH",
        git_bash.install.join("bin").into_os_string(),
    );
    if lookup(vars, "PLINK_PROTOCOL").is_none() {
        set(vars, "PLINK_PROTOCOL", OsString::from("ssh"));
    }
    if lookup(vars, "TERM").is_none() {
        set(vars, "TERM", OsString::from("xterm-256color"));
    }
    if lookup(vars, "HOME").is_none_or(OsStr::is_empty)
        && let Some(home) = launcher_home(vars)
    {
        set(vars, "HOME", home);
    }
    let mut path = git_bash.native_bin().into_os_string();
    path.push(";");
    path.push(git_bash.usr_bin());
    path.push(";");
    if let Some(home) = lookup(vars, "HOME") {
        path.push(std::path::Path::new(home).join("bin"));
        path.push(";");
    }
    if let Some(rest) = take(vars, "PATH") {
        path.push(rest);
    }
    set(vars, "PATH", path);
    set(vars, "MSYS", OsString::from("noglob"));
    user_msys
}

/// The `MSYS` bash sees, as Git's launcher sets it: `disable_pcon`, followed by a space and the user's own value when they have one (E1).
pub(crate) fn bash_msys(user: Option<&OsStr>) -> OsString {
    let mut value = OsString::from("disable_pcon");
    if let Some(user) = user {
        value.push(" ");
        value.push(user);
    }
    value
}

/// Removes a variable, name compared case-insensitively, and returns its value.
fn take(vars: &mut Vec<(OsString, OsString)>, name: &str) -> Option<OsString> {
    let at = vars
        .iter()
        .position(|(k, _)| k.to_string_lossy().eq_ignore_ascii_case(name))?;
    let (_, value) = vars.remove(at);
    vars.retain(|(k, _)| !k.to_string_lossy().eq_ignore_ascii_case(name));
    Some(value)
}

/// Sets a variable, replacing any of the same name.
fn set(vars: &mut Vec<(OsString, OsString)>, name: &str, value: OsString) {
    vars.retain(|(k, _)| !k.to_string_lossy().eq_ignore_ascii_case(name));
    vars.push((OsString::from(name), value));
}

/// Whether E2 removes the variable `name` by name.
fn removed_name(name: &str) -> bool {
    if REMOVED.iter().any(|r| name.eq_ignore_ascii_case(r)) {
        return true;
    }
    let upper = name.to_ascii_uppercase();
    if upper.starts_with(REMOVED_PREFIX) {
        return true;
    }
    ["GIT_CONFIG_KEY_", "GIT_CONFIG_VALUE_"]
        .iter()
        .any(|prefix| {
            upper
                .strip_prefix(prefix)
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// Whether a name is, or ends in, one of E3's endings.
fn secret_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    SECRET_SUFFIXES.iter().any(|s| upper.ends_with(s))
}
