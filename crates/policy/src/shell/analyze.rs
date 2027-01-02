//! Walking the shell tree: simple commands, wrappers, P4's lists, `cd` tracking and path arguments (P2 to P7, A1 to A5).

use std::collections::{BTreeSet, HashMap};

use super::issue;
use super::tree::{
    AndOr, Command, Compound, Joiner, Pipeline, RedirOp, Redirect, Script, Simple, Target, Timed,
};
use super::word::{self, Word, WordEnv};
use crate::context::Resolver;
use crate::engine::Ctx;
use crate::model::{ParseCause, ParseIssue, PathProblem};
use crate::path::{self, Flavor, NormPath, PathEnv, Resolved};
use crate::secret;

/// How a path is used by a command (A1, A3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum UseKind {
    Argument,
    ReadTarget,
    WriteTarget,
}

/// A path resolved, or why it could not be.
pub(crate) type Outcome = Result<Resolved, PathProblem>;

/// One path a command touches.
#[derive(Debug, Clone)]
pub(crate) struct PathUse {
    pub(crate) kind: UseKind,
    pub(crate) text: String,
    pub(crate) outcome: Result<Resolved, PathProblem>,
    pub(crate) word_index: Option<usize>,
}

/// One simple command (or a compound's redirects) as understood.
#[derive(Debug, Clone)]
pub(crate) struct CommandFacts {
    pub(crate) words: Vec<Word>,
    pub(crate) effective: Option<usize>,
    pub(crate) wrapping: Wrapping,
    pub(crate) origin: Origin,
    pub(crate) paths: Vec<PathUse>,
    pub(crate) runs_file: Option<NormPath>,
    pub(crate) runs_file_is_file: bool,
    pub(crate) command_path: Option<Resolved>,
    pub(crate) script_word: Option<usize>,
    pub(crate) script_direct: Option<Resolved>,
    pub(crate) script_refused: Option<String>,
    pub(crate) wrapper_paths: Vec<Resolved>,
    pub(crate) script_run: Option<NormPath>,
    pub(crate) run_files: Vec<RunFile>,
    pub(crate) secrets: Vec<String>,
}

impl CommandFacts {
    fn empty(wrapping: Wrapping, origin: Origin) -> Self {
        Self {
            words: Vec::new(),
            effective: None,
            wrapping,
            origin,
            paths: Vec::new(),
            runs_file: None,
            runs_file_is_file: false,
            command_path: None,
            script_word: None,
            script_direct: None,
            script_refused: None,
            wrapper_paths: Vec::new(),
            script_run: None,
            run_files: Vec::new(),
            secrets: Vec::new(),
        }
    }
}

/// What the resolver says is at a run file's path (A1 S2a, S2b).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunState {
    File,
    Missing,
    Folder,
}

/// One file a command runs directly, in a fully parsed Auto action (A1 S2c).
#[derive(Debug, Clone)]
pub(crate) struct RunFile {
    pub(crate) path: NormPath,
    pub(crate) state: RunState,
}

/// Whether a command was unwrapped from P6's wrappers, and whether a wrapper was named by a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wrapping {
    None,
    Bare,
    Path,
}

/// What a command entry stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// A simple command.
    Simple,
    /// `[[ … ]]` or `(( … ))`, which always ask (P2).
    Test,
    /// A compound command's redirects.
    Redirects,
}

/// Where a list sits, for `cd` tracking (P7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    Top,
    Subshell,
    /// A `{ … }` group; `true` when nothing after it in the same shell sees its folder.
    Group(bool),
    Nested,
}

impl Scope {
    /// Whether a folder change at the end of this list is never seen by a later command.
    fn ends_clean(self) -> bool {
        matches!(self, Self::Top | Self::Subshell | Self::Group(true))
    }
}

/// Options of `git subtree push` whose value may be the next word.
const SUBTREE_WITH_VALUE: [&str; 8] = [
    "--prefix",
    "--annotate",
    "--branch",
    "--message",
    "--onto",
    "-P",
    "-b",
    "-m",
];

/// Options of `git push` whose value may be the next word.
const PUSH_WITH_VALUE: [&str; 5] = [
    "--repo",
    "--push-option",
    "--recurse-submodules",
    "--receive-pack",
    "--exec",
];

/// Signs for which bash reads the word behind `>&` a second time.
const READ_TWICE: [char; 10] = ['$', '`', '\'', '"', '\\', '*', '?', '[', '<', '>'];

const BUILTINS: [&str; 12] = [
    "eval", "source", ".", "exec", "coproc", "alias", "trap", "set", "shopt", "enable", "hash",
    "builtin",
];
const STATE_CHANGERS: [&str; 6] = ["export", "unset", "declare", "typeset", "local", "readonly"];
const INTERPRETERS: [&str; 17] = [
    "bash", "sh", "zsh", "dash", "ksh", "python", "python3", "py", "pypy", "node", "deno", "bun",
    "perl", "ruby", "php", "lua", "rscript",
];
const SHELLS: [&str; 5] = ["bash", "sh", "zsh", "dash", "ksh"];
const ALWAYS_INLINE: [&str; 3] = ["pwsh", "powershell", "cmd"];
const RUNNERS: [&str; 25] = [
    "xargs", "parallel", "watch", "nohup", "setsid", "stdbuf", "winpty", "busybox", "sudo", "doas",
    "gsudo", "runas", "start", "schtasks", "at", "wmic", "wsl", "explorer", "rundll32", "mshta",
    "cscript", "wscript", "regsvr32", "env", "popd",
];
const FIND_EXEC: [&str; 4] = ["-exec", "-execdir", "-ok", "-okdir"];
const GIT_GLOBAL_REFUSED: [&str; 6] = [
    "-c",
    "-C",
    "--git-dir",
    "--work-tree",
    "--exec-path",
    "--config-env",
];
const GIT_PROGRAM_OPTIONS: [&str; 3] = ["--upload-pack", "--receive-pack", "--exec"];
const GIT_TAKES_PROGRAM: [&str; 12] = [
    "archive",
    "clone",
    "fetch",
    "fetch-pack",
    "ls-remote",
    "pull",
    "push",
    "rebase",
    "remote",
    "send-pack",
    "submodule",
    "upload-archive",
];
const GIT_GLOBAL_WITH_VALUE: [&str; 4] = [
    "--namespace",
    "--super-prefix",
    "--attr-source",
    "--shallow-file",
];

/// A command name as P4 and the wrappers see it: its base name, lower-cased, `.exe`, `.cmd`, `.bat` or `.com` stripped (W15).
pub(crate) fn command_key(word: &str) -> String {
    let base = word.rsplit(path::is_sep).next().unwrap_or(word);
    let lower = base.to_lowercase();
    for ext in [".exe", ".cmd", ".bat", ".com"] {
        if let Some(stem) = lower.strip_suffix(ext)
            && !stem.is_empty()
        {
            return stem.to_owned();
        }
    }
    lower
}

/// A bare name's comparison form for R3: lower-cased with the executable suffix stripped.
pub(crate) fn bare_key(word: &str) -> String {
    let lower = word.to_lowercase();
    for ext in [".exe", ".cmd", ".bat", ".com"] {
        if let Some(stem) = lower.strip_suffix(ext)
            && !stem.is_empty()
        {
            return stem.to_owned();
        }
    }
    lower
}

/// Whether a name is one of P4's interpreters, with versioned `python` and `pypy` names added.
pub(crate) fn is_interpreter(name: &str) -> bool {
    let versioned = |prefix: &str| {
        name.strip_prefix(prefix).is_some_and(|rest| {
            rest.starts_with(|c: char| c.is_ascii_digit())
                && rest.chars().all(|c| c.is_ascii_digit() || c == '.')
        })
    };
    INTERPRETERS.contains(&name) || versioned("python") || versioned("pypy") || name == "pythonw"
}

/// Whether an interpreter reads `word` as an option: one with `-`, and for the shells one with `+`.
fn is_interpreter_option(name: &str, word: &str) -> bool {
    word.starts_with('-') || (word.starts_with('+') && SHELLS.contains(&name))
}

/// Whether the interpreter that `path` names reads `word` as an option.
#[must_use]
pub fn reads_as_option(path: &str, word: &str) -> bool {
    is_interpreter_option(&command_key(path), word)
}

/// Whether a path's file has an interpreter's name (A1 S2c).
#[must_use]
pub fn names_interpreter(path: &str) -> bool {
    is_interpreter(&command_key(path))
}

/// Whether a name is excluded from Always allow because P4 lists it unconditionally (L2, W18).
pub(crate) fn is_unconditional_p4(name: &str) -> bool {
    BUILTINS.contains(&name)
        || STATE_CHANGERS.contains(&name)
        || is_interpreter(name)
        || ALWAYS_INLINE.contains(&name)
        || RUNNERS.contains(&name)
        || matches!(name, "time" | "nice" | "timeout" | "command")
}

/// Whether a word looks like a path (W1, W22).
pub(crate) fn looks_like_path(text: &str) -> bool {
    let mut chars = text.chars();
    let starts_drive =
        chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.next() == Some(':');
    text.contains(path::is_sep) || text.starts_with('.') || text.starts_with('~') || starts_drive
}

/// Whether a word looks like a path for A1 S2a: W1's test, or a last component with a `.` that is neither first nor last.
pub(crate) fn looks_like_script_path(text: &str) -> bool {
    let last = text.rsplit(path::is_sep).next().unwrap_or(text);
    let inner_dot = last
        .char_indices()
        .any(|(i, c)| c == '.' && i > 0 && i + c.len_utf8() < last.len());
    looks_like_path(text) || inner_dot
}

/// A1's `scheme://…` URL.
fn is_url(text: &str) -> bool {
    text.find("://").is_some_and(|i| {
        i > 0
            && text[..i].starts_with(|c: char| c.is_ascii_alphabetic())
            && text[..i]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    })
}

/// A URL (`scheme://…` or scp-style `user@host:path`), an `@scope/name` package or a `name@version` spec: not paths (A1).
fn is_not_a_path(text: &str) -> bool {
    let url = is_url(text);
    let scoped = text.strip_prefix('@').is_some_and(|rest| {
        let mut parts = rest.split('/');
        let (scope, name, extra) = (parts.next(), parts.next(), parts.next());
        scope.is_some_and(|s| !s.is_empty() && !s.contains('\\'))
            && name.is_some_and(|n| !n.is_empty() && !n.contains('\\'))
            && extra.is_none()
    });
    let versioned = text.find('@').is_some_and(|i| {
        i > 0
            && !text[..i].contains(path::is_sep)
            && !text[i + 1..].is_empty()
            && !text[i + 1..].contains(path::is_sep)
            && !text[i + 1..].contains('@')
    });
    let scp = text.split_once(':').is_some_and(|(remote, _)| {
        remote.split_once('@').is_some_and(|(user, host)| {
            !user.is_empty()
                && !host.is_empty()
                && !remote.contains(path::is_sep)
                && !host.contains('@')
        })
    });
    url || scoped || versioned || scp
}

/// Whether an option word's `=~` is unquoted as written, so its value's `~` means home (A2).
fn unquoted_tilde_value(raw: &str) -> bool {
    raw.find("=~")
        .is_some_and(|i| !raw[..i].contains(['\'', '"', '\\', '$']))
}

/// `/dev/null`, `/dev/stdout`, `/dev/stderr`, `/dev/stdin` and `NUL`: allowed, never resolved (A1).
fn is_special_target(text: &str) -> bool {
    matches!(
        text,
        "/dev/null" | "/dev/stdout" | "/dev/stderr" | "/dev/stdin"
    ) || text.eq_ignore_ascii_case("nul")
}

/// Whether a short-option cluster (`-ix`, not `--x`) holds `letter`.
fn short_cluster_has(word: &str, letter: char) -> bool {
    word.strip_prefix('-')
        .is_some_and(|rest| !rest.starts_with('-') && rest.contains(letter))
}

/// Whether `text` can name a variable.
fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether `word` is the long option `full`, with or without a value, or a start of it as git accepts.
fn is_start_of(word: &str, full: &str) -> bool {
    let name = word.split('=').next().unwrap_or("");
    name.len() > 2 && name.starts_with("--") && full.starts_with(name)
}

/// Whether the first letter of a short-option group that is one of `hits` or takes a value is one of `hits`.
fn has_short(word: &str, hits: &str, takes: &str) -> bool {
    let group = word.strip_prefix('-').filter(|r| !r.starts_with('-'));
    let first = group.and_then(|r| r.chars().find(|c| hits.contains(*c) || takes.contains(*c)));
    first.is_some_and(|c| hits.contains(c))
}

/// Whether a `git grep` word is `-O`, also behind letters that take no value, or its long form, which open the results in a program.
fn opens_pager(word: &str) -> bool {
    has_short(word, "O", "efABCm") || is_start_of(word, "--open-files-in-pager")
}

/// Whether a `git difftool` word gives the command that shows each file, also behind letters that take no value.
fn runs_difftool(word: &str) -> bool {
    let short = word.strip_prefix('-').unwrap_or("");
    short.trim_start_matches(['g', 'd', 'y']).starts_with('x') || is_start_of(word, "--extcmd")
}

/// Whether a `git clone` word gives a setting or a template folder, or names the program on the other side.
fn is_clone_form(word: &str) -> bool {
    let is_long = ["--config", "--template"]
        .iter()
        .any(|o| is_start_of(word, o));
    is_long || has_short(word, "c", "bjou") || short_cluster_has(word, 'u')
}

/// Where git's subcommand stands, behind its global options.
fn git_sub(args: &[Word]) -> Option<usize> {
    let mut i = 0;
    while let Some(word) = args.get(i).map(|a| a.text.as_str()) {
        match word {
            "--" => return Some(i + 1),
            _ if !word.starts_with('-') => return Some(i),
            _ => i += 1 + usize::from(GIT_GLOBAL_WITH_VALUE.contains(&word)),
        }
    }
    None
}

/// The words that a git command may take as the repository it pushes to, now or later.
fn push_targets(args: &[Word]) -> Vec<&str> {
    let sub = git_sub(args).unwrap_or(args.len());
    let mut texts = args.iter().skip(sub).map(|a| a.text.as_str());
    match texts.next().unwrap_or("").to_lowercase().as_str() {
        "push" | "send-pack" => push_repositories(&args[sub + 1..], &PUSH_WITH_VALUE),
        "subtree" => {
            let is_push = |i: &usize| args[*i].text == "push";
            (sub + 1..args.len())
                .filter(is_push)
                .flat_map(|i| push_repositories(&args[i + 1..], &SUBTREE_WITH_VALUE))
                .collect()
        }
        "remote" => {
            let mut words = texts.filter(|w| !w.starts_with('-'));
            match words.next() {
                Some("add" | "set-url") => words.skip(1).collect(),
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

/// The last value of `--repo`, and the first word that isn't an option or an option's value.
fn push_repositories<'w>(args: &'w [Word], with_value: &[&str]) -> Vec<&'w str> {
    let mut rest = args.iter().map(|a| a.text.as_str());
    let (mut targets, mut given) = (Vec::new(), None);
    while let Some(word) = rest.next() {
        if word == "--" {
            targets.extend(rest.next());
            break;
        }
        if !word.starts_with('-') || word == "-" {
            targets.push(word);
            break;
        }
        let is_group = has_short(word, "o", "") && word.find('o') == Some(word.len() - 1);
        let takes_next = with_value
            .iter()
            .any(|o| word == *o || is_start_of(word, o));
        let value = match word.split_once('=') {
            Some((_, value)) => Some(value),
            None if is_group || takes_next => rest.next(),
            None => None,
        };
        given = value.filter(|_| is_start_of(word, "--repo")).or(given);
    }
    targets.extend(given);
    targets
}

/// The values of the options in `named`, and the words behind all options, as bash's own commands read them; `takes` have a value too.
fn bash_options<'w>(args: &'w [Word], named: &str, takes: &str) -> (Vec<&'w str>, Vec<&'w str>) {
    let mut values = Vec::new();
    let mut i = 0;
    while let Some(word) = args.get(i).map(|a| a.text.as_str()) {
        if word == "-" || !word.starts_with('-') {
            break;
        }
        i += 1;
        if word == "--" {
            break;
        }
        let Some(at) = word.find(|c: char| named.contains(c) || takes.contains(c)) else {
            continue;
        };
        let (letter, glued) = word[at..].split_at(1);
        let value = if glued.is_empty() {
            i += 1;
            args.get(i - 1).map(|a| a.text.as_str())
        } else {
            Some(glued)
        };
        values.extend(value.filter(|_| named.contains(letter)));
    }
    let behind = args.get(i..).unwrap_or_default();
    (values, behind.iter().map(|a| a.text.as_str()).collect())
}

/// The words in which a command names what it sets: `read x`, `printf -v x` and the like.
fn set_names<'w>(name: &str, args: &'w [Word]) -> Vec<&'w str> {
    match name {
        "read" => {
            let (mut values, behind) = bash_options(args, "a", "dinNptu");
            values.extend(behind);
            values
        }
        "mapfile" | "readarray" => bash_options(args, "", "dnOsuCc").1,
        "getopts" => bash_options(args, "", "")
            .1
            .get(1)
            .copied()
            .into_iter()
            .collect(),
        "let" => args.iter().map(|a| a.text.as_str()).collect(),
        "printf" => {
            let (mut values, behind) = bash_options(args, "v", "");
            if behind.first().is_some_and(|f| writes_count(f)) {
                values.extend(&behind[1..]);
            }
            values
        }
        "wait" => bash_options(args, "p", "").0,
        _ => Vec::new(),
    }
}

/// Whether a `printf` format holds `%n`, which sets the name given for it.
fn writes_count(format: &str) -> bool {
    let plain = format.replace("%%", "");
    plain.split('%').skip(1).any(|part| {
        part.trim_start_matches(|c: char| "#0- +'.*hlLjzt".contains(c) || c.is_ascii_digit())
            .starts_with('n')
    })
}

/// The words that `let` and `declare -i` work out as a number.
fn number_words<'w>(name: &str, args: &'w [Word]) -> &'w [Word] {
    let is_number =
        STATE_CHANGERS.contains(&name) && args.iter().any(|a| short_cluster_has(&a.text, 'i'));
    if name == "let" || is_number {
        args
    } else {
        &[]
    }
}

/// Whether a word worked out as a number reads no name: a name may hold text that bash then runs.
fn reads_no_name(word: &str) -> bool {
    let value = word
        .split_once('=')
        .filter(|(name, v)| is_name(name.trim()) && !v.starts_with('='));
    !value
        .map_or(word, |(_, v)| v)
        .contains(|c: char| c.is_alphabetic() || c == '_')
}

/// The words of a command that sets nothing for later, or asks for it anyway, in which bash still runs an index.
fn index_words<'w>(name: &str, args: &'w [Word]) -> Vec<&'w str> {
    let texts = args.iter().map(|a| a.text.as_str());
    match name {
        "test" | "[" => texts
            .clone()
            .zip(texts.skip(1))
            .filter_map(|(before, word)| (before == "-v").then_some(word))
            .collect(),
        _ if STATE_CHANGERS.contains(&name) => texts.collect(),
        _ => Vec::new(),
    }
}

/// Whether an unquoted heredoc holds an expansion other than `$name` and `${name}`.
fn is_unsure_heredoc(text: &str) -> bool {
    let unescaped = text.replace("\\\\", "");
    let mut parts = unescaped.split('$');
    let mut before = parts.next().unwrap_or("");
    parts.any(|part| {
        let is_escaped = before.ends_with('\\');
        before = part;
        let braced = part
            .strip_prefix('{')
            .map(|p| p.split('}').next().unwrap_or(""));
        !is_escaped && (part.starts_with('[') || braced.is_some_and(|n| !is_name(n)))
    })
}

/// The parts of `name=value` that bash expands from `~`: after the `=`, and after each `:`, when neither is quoted.
fn home_values(raw: &str) -> Vec<&str> {
    let Some((name, value)) = raw.split_once('=') else {
        return Vec::new();
    };
    let is_set = is_name(name.strip_suffix('+').unwrap_or(name));
    let mut parts = Vec::new();
    let (mut quote, mut start, mut escaped) = (None, 0, false);
    for (i, c) in value.char_indices() {
        match (c, quote) {
            _ if escaped => escaped = false,
            ('\\', None | Some('"')) => escaped = true,
            ('\'' | '"', None) => quote = Some(c),
            (_, Some(q)) if q == c => quote = None,
            (':', None) => {
                parts.push(&value[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&value[start..]);
    parts.retain(|p| is_set && p.starts_with('~'));
    parts
}

/// The git form that makes the action not fully parsed, if any (P4, W15, W22).
fn git_form(args: &[Word]) -> Option<String> {
    for a in args {
        let name = a.text.split('=').next().unwrap_or("");
        if matches!(name, "--upload-pack" | "--receive-pack") {
            return Some(a.text.clone());
        }
    }
    let i = git_sub(args).unwrap_or(args.len());
    for word in args[..i].iter().map(|a| a.text.as_str()) {
        let name = word.split('=').next().unwrap_or("");
        let attached = word.starts_with("-c") || word.starts_with("-C");
        if GIT_GLOBAL_REFUSED.contains(&name) || attached {
            return Some(word.to_owned());
        }
    }
    let sub = args.get(i)?.text.to_lowercase();
    let rest = &args[i + 1..];
    let any = |f: &dyn Fn(&str) -> bool| rest.iter().find(|w| f(&w.text)).map(|w| w.text.clone());
    if GIT_TAKES_PROGRAM.contains(&sub.as_str())
        && let Some(form) = any(&|w| GIT_PROGRAM_OPTIONS.iter().any(|o| is_start_of(w, o)))
    {
        return Some(form);
    }
    match sub.as_str() {
        "config" | "filter-branch" => Some(sub),
        "submodule" => any(&|w| w == "foreach"),
        "bisect" => any(&|w| w == "run"),
        "rebase" => any(&|w| short_cluster_has(w, 'x')),
        "grep" => any(&opens_pager),
        "difftool" => any(&runs_difftool),
        "clone" => any(&is_clone_form),
        "init" | "init-db" => any(&|w| is_start_of(w, "--template")),
        "fetch" | "pull" | "ls-remote" => any(&|w| short_cluster_has(w, 'u')),
        _ => None,
    }
}

/// What P6 makes of word 0 of `arg`.
enum Wrap {
    /// Not a wrapper: the command word.
    No,
    /// A wrapper taking this many words before the next command word, or `None` for a form P6 doesn't unwrap.
    Takes(Option<usize>),
}

/// P6's wrapper at word 0 of `arg` (W16).
fn wrapper_step<'a>(arg: impl Fn(usize) -> Option<&'a str>) -> Wrap {
    let is_option = |k: usize| arg(k).is_some_and(|a| a.starts_with('-'));
    let Some(first) = arg(0) else {
        return Wrap::No;
    };
    Wrap::Takes(match command_key(first).as_str() {
        "time" | "command" => (!is_option(1)).then_some(1),
        "nice" => {
            if arg(1) == Some("-n") && arg(2).is_some_and(is_number) {
                Some(3)
            } else {
                (!is_option(1)).then_some(1)
            }
        }
        "timeout" => arg(1).filter(|a| is_duration(a)).map(|_| 2),
        "env" => None,
        _ => return Wrap::No,
    })
}

/// The command word a simple command runs after P6's wrappers (W16), as the engine unwraps them; `None` when a wrapper runs nothing or takes a form P6 doesn't unwrap.
#[must_use]
pub fn effective_command(words: &[String]) -> Option<&str> {
    let mut e = 0;
    loop {
        let word = words.get(e)?;
        match wrapper_step(|k| words.get(e + k).map(String::as_str)) {
            Wrap::No => return Some(word),
            Wrap::Takes(step) => e += step?,
        }
    }
}

/// Whether a word is a `nice -n` value: a non-negative number (P6).
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// Whether a word is a `timeout` duration.
fn is_duration(text: &str) -> bool {
    let body = text.strip_suffix(['s', 'm', 'h', 'd']).unwrap_or(text);
    let mut parts = body.splitn(2, '.');
    let whole = parts.next().unwrap_or("");
    let frac = parts.next();
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    match frac {
        None => !whole.is_empty() && digits(whole),
        Some(f) => (!whole.is_empty() || !f.is_empty()) && digits(whole) && digits(f),
    }
}

/// Walks a parsed command, resolving paths through the caller's resolver.
pub(crate) struct Walker<'a> {
    pub(crate) env: &'a PathEnv,
    pub(crate) words_env: &'a WordEnv,
    workspace: &'a NormPath,
    pub(crate) resolver: &'a dyn Resolver,
    pub(crate) commands: Vec<CommandFacts>,
    pub(crate) issues: Vec<ParseIssue>,
    pub(crate) header_secrets: Vec<String>,
    pub(crate) unresolved_runs: Vec<(ParseIssue, Option<ParseIssue>)>,
    auto: bool,
    state_changes: Vec<usize>,
    /// The names that `for … in` loops set.
    loop_names: BTreeSet<String>,
    /// The names in `for ((…))` headers.
    header_names: BTreeSet<String>,
    resolved: HashMap<String, Vec<(NormPath, Outcome)>>,
}

impl<'a> Walker<'a> {
    pub(crate) fn new(ctx: &'a Ctx, resolver: &'a dyn Resolver, auto: bool) -> Self {
        Self {
            env: &ctx.env,
            words_env: &ctx.words,
            workspace: &ctx.workspace,
            resolver,
            commands: Vec::new(),
            issues: Vec::new(),
            header_secrets: Vec::new(),
            unresolved_runs: Vec::new(),
            auto,
            state_changes: Vec::new(),
            loop_names: BTreeSet::new(),
            header_names: BTreeSet::new(),
            resolved: HashMap::new(),
        }
    }

    fn note(&mut self, cause: ParseCause, detail: &str) {
        self.issues.push(ParseIssue {
            cause,
            detail: Some(detail.to_owned()),
            path_problem: None,
        });
    }

    /// A1 S2c: an unresolvable path command or wrapper word in Auto, inline code unless O1 denies the action, then P2.1's own issue if it has one.
    fn note_unresolved_run(&mut self, detail: &str, problem: PathProblem, p21: Option<ParseCause>) {
        let issue = |cause| ParseIssue {
            cause,
            detail: Some(detail.to_owned()),
            path_problem: Some(problem),
        };
        self.unresolved_runs
            .push((issue(ParseCause::Interpreter), p21.map(issue)));
    }

    fn note_path(&mut self, cause: ParseCause, detail: &str, problem: PathProblem) {
        self.issues.push(ParseIssue {
            cause,
            detail: Some(detail.to_owned()),
            path_problem: Some(problem),
        });
    }

    fn eval(&self, raw: &str) -> Word {
        word::evaluate(raw, self.words_env)
    }

    /// Resolves a word's text as a Git Bash path from `cwd` (A2), once per text and folder.
    fn resolve(&mut self, text: &str, cwd: &NormPath) -> Result<Resolved, PathProblem> {
        if let Some(known) = self
            .resolved
            .get(text)
            .and_then(|seen| seen.iter().find(|(folder, _)| folder.keys() == cwd.keys()))
        {
            return known.1.clone();
        }
        let outcome = path::lexical(text, Flavor::BashWord, cwd, self.env)
            .and_then(|lex| path::resolve(&lex, self.resolver));
        self.resolved
            .entry(text.to_owned())
            .or_default()
            .push((cwd.clone(), outcome.clone()));
        outcome
    }

    /// Walks the whole command from the start folder, then applies the export-before-command rule.
    pub(crate) fn walk(&mut self, script: &Script, start: &NormPath) {
        self.walk_script(script, start, Scope::Top);
        let last = self.commands.len();
        let shared = self.loop_names.intersection(&self.header_names).next();
        if let Some(name) = shared.cloned() {
            self.note(ParseCause::UnknownWord, &name);
        }
        if self.state_changes.iter().any(|i| i + 1 < last) {
            self.issues.push(issue(ParseCause::StateBeforeCommand));
        }
    }

    fn walk_script(&mut self, script: &Script, cwd: &NormPath, scope: Scope) {
        let n = script.items.len();
        for (idx, item) in script.items.iter().enumerate() {
            if item.background {
                self.issues.push(issue(ParseCause::Background));
            }
            self.walk_and_or(&item.list, cwd, scope, idx + 1 == n && !item.background);
        }
    }

    /// A pipeline that is a lone `cd` or `pushd`, the only form P7 may track.
    fn cd_candidate<'p>(&self, p: &'p Pipeline) -> Option<&'p Simple> {
        if p.bang || p.timed != Timed::No || p.commands.len() != 1 {
            return None;
        }
        let Command::Simple(s) = &p.commands[0] else {
            return None;
        };
        let first = self.eval(s.words.first()?);
        (first.known && matches!(command_key(&first.text).as_str(), "cd" | "pushd")).then_some(s)
    }

    fn walk_and_or(&mut self, list: &AndOr, cwd: &NormPath, scope: Scope, is_last: bool) {
        let all_and = list.rest.iter().all(|(j, _)| *j == Joiner::And);
        let trackable = scope.ends_clean() && all_and && is_last;
        let mut cur = cwd.clone();
        let count = list.rest.len() + 1;
        let pipelines = std::iter::once(&list.first).chain(list.rest.iter().map(|(_, p)| p));
        for (j, p) in pipelines.enumerate() {
            if let Some(simple) = self.cd_candidate(p) {
                if let Some(next) = self.walk_cd(simple, &cur, trackable) {
                    cur = next;
                }
            } else {
                let tail = scope.ends_clean() && is_last && j + 1 == count;
                self.walk_pipeline(p, &cur, tail);
            }
        }
    }

    /// A `cd` with no options and one known target that exists as a folder is tracked (P7).
    fn walk_cd(&mut self, simple: &Simple, cwd: &NormPath, trackable: bool) -> Option<NormPath> {
        let mut next = None;
        if trackable
            && simple.assignments.is_empty()
            && simple.redirects.is_empty()
            && simple.substitutions.is_empty()
            && simple.words.len() == 2
        {
            let target = self.eval(&simple.words[1]);
            if target.known
                && !target.text.is_empty()
                && !target.text.starts_with('-')
                && let Ok(r) = self.resolve(&target.text, cwd)
                && r.exists
                && r.is_folder
            {
                next = Some(r.given);
            }
        }
        self.analyse_simple(simple, cwd, next.is_some(), Wrapping::None);
        next
    }

    fn walk_pipeline(&mut self, p: &Pipeline, cwd: &NormPath, tail: bool) {
        if p.timed == Timed::Posix {
            self.note(ParseCause::Wrapper, "time -p");
        }
        let wrapping = if p.timed == Timed::No {
            Wrapping::None
        } else {
            Wrapping::Bare
        };
        for cmd in &p.commands {
            self.walk_command(cmd, cwd, wrapping, tail || p.commands.len() > 1);
        }
    }

    fn walk_command(&mut self, cmd: &Command, cwd: &NormPath, wrapping: Wrapping, tail: bool) {
        match cmd {
            Command::Simple(s) => self.analyse_simple(s, cwd, false, wrapping),
            Command::Compound(c, redirects) => {
                if !redirects.is_empty() {
                    let mut facts = CommandFacts::empty(wrapping, Origin::Redirects);
                    self.redirects(redirects, cwd, &mut facts);
                    self.commands.push(facts);
                }
                self.walk_compound(c, cwd, tail);
            }
            Command::Function(body) => {
                self.issues.push(issue(ParseCause::FunctionDefinition));
                self.walk_command(body, cwd, Wrapping::None, false);
            }
        }
    }

    fn check_words(&mut self, words: &[Word]) {
        for w in words {
            if !w.known {
                self.note(ParseCause::UnknownWord, &w.raw);
            }
            if w.substitution {
                self.note(ParseCause::CommandSubstitution, &w.raw);
            }
        }
    }

    fn secrets_of(words: &[Word]) -> Vec<String> {
        let mut hits = Vec::new();
        for w in words {
            for text in [&w.text, &w.raw] {
                if let Some(hit) = secret::secret_in_word(text) {
                    hits.push(hit);
                    break;
                }
            }
        }
        hits
    }

    fn arithmetic(&mut self, text: &str) {
        if text.contains('$') || text.contains('`') {
            self.note(ParseCause::UnknownWord, text);
        }
    }

    /// A loop that sets a name with a capital letter asks, as an assignment does (P4).
    fn loop_name(&mut self, name: &str) {
        if name.contains(char::is_uppercase) {
            self.note(ParseCause::Assignment, name);
        }
    }

    /// The names a command sets, which count as a loop's do; an index, or the callback of `mapfile`, is run as text.
    fn names(&mut self, command: &str, args: &[Word]) {
        for word in number_words(command, args) {
            let is_option = command != "let" && word.text.starts_with('-');
            if !is_option && !reads_no_name(&word.text) {
                self.note(ParseCause::UnknownWord, &word.text);
            }
        }
        let names = set_names(command, args);
        for word in names.iter().chain(&index_words(command, args)) {
            if word.contains('[') {
                self.note(ParseCause::UnknownWord, word);
            }
        }
        for word in names {
            self.loop_name(word);
            let parts = word.split(|c: char| !c.is_alphanumeric() && c != '_');
            self.loop_names.extend(parts.map(str::to_owned));
        }
        if matches!(command, "mapfile" | "readarray") {
            for callback in bash_options(args, "C", "dnOsuc").0 {
                self.note(ParseCause::UnknownWord, callback);
            }
        }
    }

    /// A `for ((…))` header: each name is known only when the header's first part sets it to a plain number.
    fn loop_header(&mut self, parts: &[String]) {
        let set: Vec<&str> = parts
            .first()
            .into_iter()
            .flat_map(|first| first.split(','))
            .map_while(|one| one.split_once('='))
            .map_while(|(name, value)| is_number(value.trim()).then_some(name.trim()))
            .collect();
        for text in parts {
            self.arithmetic(text);
            let names = text
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .filter(|n| !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()));
            for name in names.clone() {
                self.loop_name(name);
                self.header_names.insert(name.to_owned());
            }
            if text.contains(['"', '\'', '\\']) || names.clone().any(|n| !set.contains(&n)) {
                self.note(ParseCause::UnknownWord, text);
            }
        }
    }

    fn pseudo(&mut self, words: Vec<Word>) {
        let mut facts = CommandFacts::empty(Wrapping::None, Origin::Test);
        facts.secrets = Self::secrets_of(&words);
        facts.effective = (!words.is_empty()).then_some(0);
        facts.words = words;
        self.commands.push(facts);
    }

    fn walk_compound(&mut self, c: &Compound, cwd: &NormPath, tail: bool) {
        match c {
            Compound::Subshell(s) => self.walk_script(s, cwd, Scope::Subshell),
            Compound::Group(s) => self.walk_script(s, cwd, Scope::Group(tail)),
            Compound::Block {
                header,
                variable,
                patterns,
                arithmetic,
                bodies,
            } => {
                let words: Vec<Word> = header.iter().map(|h| self.eval(h)).collect();
                self.check_words(&words);
                let secrets = Self::secrets_of(&words);
                self.header_secrets.extend(secrets);
                if let Some(name) = variable {
                    self.loop_name(name);
                    self.loop_names.insert(name.clone());
                }
                for raw in patterns.iter().filter(|p| p.contains(['$', '`'])) {
                    let word = self.eval(raw);
                    self.check_words(&[word]);
                }
                self.loop_header(arithmetic);
                for b in bodies {
                    self.walk_script(b, cwd, Scope::Nested);
                }
            }
            Compound::Arithmetic(text) => {
                self.arithmetic(text);
                let words = vec![Word {
                    raw: "((".to_owned(),
                    text: "((".to_owned(),
                    known: true,
                    substitution: false,
                }];
                self.pseudo(words);
            }
            Compound::Test(raw) => {
                let mut words = vec![Word {
                    raw: "[[".to_owned(),
                    text: "[[".to_owned(),
                    known: true,
                    substitution: false,
                }];
                words.extend(raw.iter().map(|w| self.eval(w)));
                self.check_words(&words);
                self.pseudo(words);
            }
            Compound::Coproc(inner) => {
                self.note(ParseCause::ShellBuiltin, "coproc");
                self.walk_command(inner, cwd, Wrapping::None, false);
            }
        }
    }

    /// Unwraps P6's wrappers in turn (W16) to the effective command; a wrapper named by a path blocks allow rules.
    fn unwrap(
        &mut self,
        words: &[Word],
        cwd: &NormPath,
        facts: &mut CommandFacts,
    ) -> Option<usize> {
        let mut e = 0;
        loop {
            let Some(w) = words.get(e) else {
                self.note(ParseCause::Wrapper, "nothing to run");
                return None;
            };
            if !w.known {
                return Some(e);
            }
            let Wrap::Takes(step) = wrapper_step(|k| words.get(e + k).map(|w| w.text.as_str()))
            else {
                return Some(e);
            };
            if w.text.contains(path::is_sep) {
                facts.wrapping = Wrapping::Path;
                if self.auto {
                    match self.resolve(&w.text, cwd) {
                        Ok(r) => facts.wrapper_paths.push(r),
                        Err(problem) => self.note_unresolved_run(&w.text, problem, None),
                    }
                }
            } else if facts.wrapping == Wrapping::None {
                facts.wrapping = Wrapping::Bare;
            }
            let Some(step) = step else {
                self.note(ParseCause::Wrapper, &w.text);
                return None;
            };
            e += step;
        }
    }

    /// Auto's script word (A1 S2d, S2e, S2f): the word after `deno` or `bun`'s `run`, else A4's; an option after `run`, a URL or a special target is inline code.
    fn auto_script(
        &mut self,
        words: &[Word],
        e: usize,
        name: &str,
        script: usize,
    ) -> Option<usize> {
        let is_run = matches!(name, "deno" | "bun") && words[script].text == "run";
        let candidate = if is_run {
            match words.get(script + 1) {
                None => return None,
                Some(w) if w.text.starts_with('-') => {
                    self.note(ParseCause::Interpreter, &words[e].text);
                    return None;
                }
                Some(_) => script + 1,
            }
        } else {
            script
        };
        let text = &words[candidate].text;
        if is_url(text) || is_special_target(text) {
            self.note(ParseCause::Interpreter, text);
            return None;
        }
        Some(candidate)
    }

    /// P4's command-name checks on the effective command; returns the interpreter's script word, if any, and Auto's.
    fn command_checks(
        &mut self,
        words: &[Word],
        e: usize,
        cd_ok: bool,
    ) -> (Option<usize>, Option<usize>) {
        let name = command_key(&words[e].text);
        let args = &words[e + 1..];
        let mut script = None;
        let mut auto_script = None;
        if BUILTINS.contains(&name.as_str()) {
            self.note(ParseCause::ShellBuiltin, &name);
        }
        if STATE_CHANGERS.contains(&name.as_str()) {
            self.state_changes.push(self.commands.len());
        }
        self.names(&name, args);
        if is_interpreter(&name) {
            match args.first() {
                Some(first) if !is_interpreter_option(&name, &first.text) => {
                    script = Some(e + 1);
                    if self.auto {
                        auto_script = self.auto_script(words, e, &name, e + 1);
                    }
                }
                _ => self.note(ParseCause::Interpreter, &name),
            }
        }
        if ALWAYS_INLINE.contains(&name.as_str()) {
            self.note(ParseCause::Interpreter, &name);
        }
        if RUNNERS.contains(&name.as_str()) {
            let cause = if name == "popd" {
                ParseCause::WorkingFolder
            } else {
                ParseCause::Runner
            };
            self.note(cause, &name);
        }
        if name == "find"
            && let Some(a) = args.iter().find(|a| FIND_EXEC.contains(&a.text.as_str()))
        {
            self.note(ParseCause::FindExec, &a.text);
        }
        if name == "git"
            && let Some(form) = git_form(args)
        {
            self.note(ParseCause::GitForm, &form);
        }
        if matches!(name.as_str(), "cd" | "pushd") && !cd_ok {
            self.note(ParseCause::WorkingFolder, &name);
        }
        (script, auto_script)
    }

    /// Whether git takes a repository name as a folder of the workspace, whose hooks a push runs; one outside asks as a path.
    fn is_local_repository(&mut self, target: &str, cwd: &NormPath) -> bool {
        let is_remote = target.split_once(':').is_some_and(|(host, _)| {
            host.len() > 1 && !host.contains(path::is_sep) && !host.eq_ignore_ascii_case("file")
        });
        let workspace = self.workspace;
        let is_one = |r: Resolved| {
            r.final_path.starts_with(workspace)
                && (looks_like_path(target) || (r.exists && r.is_folder))
        };
        let is_folder = [target, &format!("{target}.git")]
            .iter()
            .any(|t| self.resolve(t, cwd).is_ok_and(is_one));
        !is_remote && (is_url(target) || is_folder)
    }

    /// Records a path problem as a parse issue when it makes the action not fully parsed.
    fn path_issue(&mut self, kind: UseKind, text: &str, problem: PathProblem) {
        if problem == PathProblem::RemoteLink {
            return;
        }
        if kind == UseKind::Argument && problem.is_refused_form() {
            self.note_path(ParseCause::RefusedForm, text, problem);
        } else if kind == UseKind::Argument || !problem.is_refused_form() {
            self.note_path(ParseCause::UnresolvablePath, text, problem);
        }
    }

    /// A1: argument words that are not options, `--name=value` values that look like paths.
    fn arguments(&mut self, words: &[Word], from: usize, cwd: &NormPath, facts: &mut CommandFacts) {
        let mut after_dashes = false;
        for (idx, w) in words.iter().enumerate().skip(from) {
            if !w.known {
                continue;
            }
            for part in home_values(&w.raw) {
                let value = self.eval(part);
                self.check_words(std::slice::from_ref(&value));
                let outcome = self.resolve(&value.text, cwd);
                if let Err(problem) = outcome {
                    self.path_issue(UseKind::Argument, part, problem);
                }
                facts.paths.push(PathUse {
                    kind: UseKind::Argument,
                    text: part.to_owned(),
                    outcome,
                    word_index: Some(idx),
                });
            }
            let t = w.text.as_str();
            let candidate = if !after_dashes && t == "--" {
                after_dashes = true;
                continue;
            } else if !after_dashes && t.starts_with('-') && t != "-" {
                match t.split_once('=') {
                    Some((_, v)) if looks_like_path(v) => v,
                    _ => continue,
                }
            } else {
                t
            };
            if candidate.is_empty()
                || candidate == "-"
                || is_not_a_path(candidate)
                || is_special_target(candidate)
            {
                continue;
            }
            if !looks_like_path(candidate) && candidate.contains(':') {
                continue;
            }
            let outcome = if candidate.starts_with('~') && unquoted_tilde_value(&w.raw) {
                path::lexical(candidate, Flavor::Bash, cwd, self.env)
                    .and_then(|lex| path::resolve(&lex, self.resolver))
            } else {
                self.resolve(candidate, cwd)
            };
            if let Err(problem) = outcome {
                self.path_issue(UseKind::Argument, candidate, problem);
            }
            facts.paths.push(PathUse {
                kind: UseKind::Argument,
                text: candidate.to_owned(),
                outcome,
                word_index: Some(idx),
            });
        }
    }

    fn redirects(&mut self, redirects: &[Redirect], cwd: &NormPath, facts: &mut CommandFacts) {
        for r in redirects {
            match (&r.op, &r.target) {
                (_, Target::Body { text, end, expands }) => {
                    let is_unsure = *expands && is_unsure_heredoc(text);
                    if text.contains("$(") || text.contains('`') || is_unsure {
                        self.issues.push(issue(ParseCause::HeredocSubstitution));
                    }
                    if end.contains(['$', '`']) {
                        self.note(ParseCause::UnknownWord, end);
                    }
                }
                (_, Target::Fd) => {}
                (_, Target::Substitution(script)) => {
                    self.issues.push(issue(ParseCause::ProcessSubstitution));
                    self.walk_script(script, cwd, Scope::Nested);
                }
                (RedirOp::HereString, Target::Word(raw)) => {
                    let w = self.eval(raw);
                    self.check_words(std::slice::from_ref(&w));
                    facts
                        .secrets
                        .extend(Self::secrets_of(std::slice::from_ref(&w)));
                }
                (op, Target::Word(raw)) => {
                    let w = self.eval(raw);
                    self.check_words(std::slice::from_ref(&w));
                    if !w.known {
                        continue;
                    }
                    let t = w.text.as_str();
                    let descriptor =
                        t == "-" || (!t.is_empty() && t.chars().all(|c| c.is_ascii_digit()));
                    if matches!(op, RedirOp::DupInput | RedirOp::DupOutput) && descriptor {
                        if w.raw.len() > 1 && w.raw.starts_with('-') {
                            self.note(ParseCause::UnknownWord, &w.raw);
                        }
                        continue;
                    }
                    facts
                        .secrets
                        .extend(Self::secrets_of(std::slice::from_ref(&w)));
                    let duplicates = matches!(op, RedirOp::DupInput | RedirOp::DupOutput);
                    let home = self
                        .words_env
                        .tilde
                        .as_deref()
                        .filter(|_| raw.starts_with('~'));
                    let own = home.and_then(|h| t.strip_prefix(h)).unwrap_or(t);
                    if duplicates && (own.starts_with('~') || own.contains(READ_TWICE)) {
                        self.note(ParseCause::UnknownWord, &w.raw);
                    }
                    if duplicates && t.starts_with('-') {
                        let word = self.eval(&t[1..]);
                        facts.secrets.extend(Self::secrets_of(&[word]));
                        self.note(ParseCause::UnknownWord, &w.raw);
                        if raw.starts_with('-') {
                            continue;
                        }
                    }
                    if is_special_target(t) {
                        continue;
                    }
                    let kind = if matches!(op, RedirOp::Read | RedirOp::DupInput) {
                        UseKind::ReadTarget
                    } else {
                        UseKind::WriteTarget
                    };
                    let outcome = if t.is_empty() {
                        Err(PathProblem::ResolverError)
                    } else {
                        self.resolve(t, cwd)
                    };
                    if let Err(problem) = outcome {
                        self.path_issue(kind, t, problem);
                    }
                    facts.paths.push(PathUse {
                        kind,
                        text: t.to_owned(),
                        outcome,
                        word_index: None,
                    });
                }
            }
        }
    }

    fn analyse_simple(&mut self, s: &Simple, cwd: &NormPath, cd_ok: bool, wrapping: Wrapping) {
        let assignments: Vec<Word> = s.assignments.iter().map(|a| self.eval(a)).collect();
        if let Some(first) = assignments.first() {
            self.note(ParseCause::Assignment, &first.raw);
        }
        for sub in &s.substitutions {
            self.issues.push(issue(ParseCause::ProcessSubstitution));
            self.walk_script(sub, cwd, Scope::Nested);
        }
        let words: Vec<Word> = s.words.iter().map(|w| self.eval(w)).collect();
        self.check_words(&words);
        self.check_words(&assignments);
        let mut secrets = Self::secrets_of(&words);
        secrets.extend(Self::secrets_of(&assignments));
        let mut facts = CommandFacts::empty(wrapping, Origin::Simple);
        facts.secrets = secrets;
        let mut script = None;
        if words.first().is_some_and(|w| w.known) {
            let effective = self.unwrap(&words, cwd, &mut facts);
            facts.effective = effective;
            if let Some(e) = effective
                && words[e].known
            {
                (script, facts.script_word) = self.command_checks(&words, e, cd_ok);
                self.arguments(&words, e + 1, cwd, &mut facts);
                if command_key(&words[e].text) == "git" {
                    for target in push_targets(&words[e + 1..]) {
                        if self.is_local_repository(target, cwd) {
                            self.note(ParseCause::GitForm, target);
                        }
                    }
                }
                if let Some(idx) = facts.script_word
                    && words[idx].known
                    && !facts.paths.iter().any(|p| p.word_index == Some(idx))
                {
                    let text = &words[idx].text;
                    let bare_runner = !words[e].text.contains(path::is_sep)
                        && matches!(command_key(&words[e].text).as_str(), "bun" | "deno");
                    match self.resolve(text, cwd) {
                        Ok(r) => facts.script_direct = Some(r),
                        Err(PathProblem::RemoteLink) => facts.script_refused = Some(text.clone()),
                        Err(PathProblem::Stream) if bare_runner => {}
                        Err(problem) => self.note_path(ParseCause::Interpreter, text, problem),
                    }
                }
                let command = &words[e].text;
                if command.contains(path::is_sep) {
                    match self.resolve(command, cwd) {
                        Ok(r) => {
                            facts.runs_file = Some(r.final_path.clone());
                            facts.runs_file_is_file = r.exists && !r.is_folder;
                            facts.command_path = Some(r);
                        }
                        Err(problem) => {
                            let cause = if problem.is_refused_form() {
                                ParseCause::RefusedForm
                            } else {
                                ParseCause::UnresolvablePath
                            };
                            if self.auto {
                                self.note_unresolved_run(command, problem, Some(cause));
                            } else {
                                self.note_path(cause, command, problem);
                            }
                        }
                    }
                }
            }
        }
        self.redirects(&s.redirects, cwd, &mut facts);
        if let Some(idx) = script {
            let file = facts.paths.iter().find(|p| p.word_index == Some(idx));
            if let Some(PathUse { outcome: Ok(r), .. }) = file
                && r.exists
                && !r.is_folder
            {
                facts.runs_file = Some(r.final_path.clone());
                facts.runs_file_is_file = true;
            }
        }
        facts.words = words;
        self.commands.push(facts);
    }
}

fn run_state(r: &Resolved) -> RunState {
    match (r.exists, r.is_folder) {
        (false, _) => RunState::Missing,
        (true, true) => RunState::Folder,
        (true, false) => RunState::File,
    }
}

/// Whether the action names `target` as a redirect write target anywhere, or as a path-looking argument of another command (A1 S2a).
fn named_elsewhere(commands: &[CommandFacts], own: usize, target: &NormPath) -> bool {
    commands.iter().enumerate().any(|(j, c)| {
        c.paths.iter().any(|p| {
            let same = p
                .outcome
                .as_ref()
                .is_ok_and(|o| o.final_path.keys() == target.keys());
            same && match p.kind {
                UseKind::WriteTarget => true,
                UseKind::Argument => j != own && looks_like_script_path(&p.text),
                UseKind::ReadTarget => false,
            }
        })
    })
}

/// One command's run file for its script word, and whether `runs_file` reports it (A1 S2 to S2b, S2f).
fn script_file(commands: &[CommandFacts], own: usize, e: usize) -> Option<(RunFile, bool)> {
    let c = &commands[own];
    let idx = c.script_word?;
    let found = c
        .paths
        .iter()
        .find(|p| p.kind == UseKind::Argument && p.word_index == Some(idx));
    let (r, text, a1_path) = match (found, &c.script_direct) {
        (
            Some(PathUse {
                outcome: Ok(r),
                text,
                ..
            }),
            _,
        ) => (r, text.as_str(), true),
        (None, Some(r)) => (r, c.words[idx].text.as_str(), false),
        _ => return None,
    };
    let shaped = looks_like_script_path(text);
    let state = run_state(r);
    let counted = match state {
        RunState::File => true,
        RunState::Folder => {
            shaped || !matches!(command_key(&c.words[e].text).as_str(), "deno" | "bun")
        }
        RunState::Missing => a1_path && (shaped || named_elsewhere(commands, own, &r.final_path)),
    };
    counted.then(|| {
        let file = RunFile {
            path: r.final_path.clone(),
            state,
        };
        (file, a1_path)
    })
}

/// One command's run files in word order (A1 S2c): path wrapper words, the path command word unless it is an interpreter outside the workspace, then its counted script word.
fn run_files_of(
    commands: &[CommandFacts],
    own: usize,
    workspace: &NormPath,
) -> (Vec<RunFile>, Option<NormPath>) {
    let c = &commands[own];
    let mut files: Vec<RunFile> = Vec::new();
    let Some(e) = c.effective.filter(|_| c.origin == Origin::Simple) else {
        return (files, None);
    };
    let mut add = |r: &Resolved, state: RunState| {
        if !files.iter().any(|f| f.path.keys() == r.final_path.keys()) {
            files.push(RunFile {
                path: r.final_path.clone(),
                state,
            });
        }
    };
    for r in &c.wrapper_paths {
        add(r, run_state(r));
    }
    if let Some(r) = c.command_path.as_ref().filter(|r| {
        r.final_path.starts_with(workspace) || !is_interpreter(&command_key(&c.words[e].text))
    }) {
        add(r, run_state(r));
    }
    let mut script_run = None;
    if let Some((file, reported)) = script_file(commands, own, e) {
        if reported {
            script_run = Some(file.path.clone());
        }
        if !files.iter().any(|f| f.path.keys() == file.path.keys()) {
            files.push(file);
        }
    }
    (files, script_run)
}

/// Fills every command's run files and Auto's `runs_file`, in a fully parsed Auto action (A1 S2c, V2).
pub(crate) fn find_run_files(commands: &mut [CommandFacts], workspace: &NormPath) {
    let found: Vec<_> = (0..commands.len())
        .map(|i| run_files_of(commands, i, workspace))
        .collect();
    for (c, (files, script)) in commands.iter_mut().zip(found) {
        c.run_files = files;
        c.script_run = script;
    }
}
