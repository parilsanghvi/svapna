//! Paths in a call's input (V2.6 MCP3 part 3, step 3): a program or a service on this PC reads what a path names, past svapna's own file rules. Blocking.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use svapna_winsys::fsinfo;

use super::paths::{Sandbox, follow_path, is_secret_path};

/// Longer texts, and those of several lines, are never one path.
const MAX_PATH_CHARS: usize = 4_096;

/// What the paths in an input mean for the call.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathNotes {
    /// The texts that are a path to a secret file: the call is refused.
    pub refused: Vec<String>,
    /// The texts the card must name: a path into svapna's folder, or a mention of it or of a secret file.
    pub named: Vec<String>,
}

/// Looks at every text of an input, names included; relative paths start at `base`.
#[must_use]
pub fn look(input: &Map<String, Value>, base: &Path, home: &Path) -> PathNotes {
    let sandbox = Sandbox::with_base(base, base, home);
    let home_text = plain_text(&home.to_string_lossy());
    let mut notes = PathNotes::default();
    let mut add = |text: &str| match kind_of(text, base, &sandbox, &home_text) {
        Kind::Fine => {}
        Kind::Secret => push_new(&mut notes.refused, text),
        Kind::Named => push_new(&mut notes.named, text),
    };
    let mut left: Vec<&Value> = Vec::new();
    for (name, value) in input {
        add(name);
        left.push(value);
    }
    while let Some(value) = left.pop() {
        match value {
            Value::String(text) => add(text),
            Value::Array(items) => left.extend(items),
            Value::Object(map) => {
                for (name, value) in map {
                    add(name);
                    left.push(value);
                }
            }
            _ => {}
        }
    }
    notes
}

fn push_new(list: &mut Vec<String>, text: &str) {
    let text = super::text::one_line(text, 200);
    if !list.contains(&text) {
        list.push(text);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Fine,
    Named,
    Secret,
}

/// The heavier of what a text means as it is and with its percent signs undone.
fn kind_of(text: &str, base: &Path, sandbox: &Sandbox, home_text: &str) -> Kind {
    let as_it_is = kind_of_one(text, base, sandbox, home_text);
    let undone = percent_decoded(text).filter(|undone| undone != text);
    let undone = undone.map(|undone| kind_of_one(&undone, base, sandbox, home_text));
    undone.map_or(as_it_is, |undone| undone.max(as_it_is))
}

fn kind_of_one(text: &str, base: &Path, sandbox: &Sandbox, home_text: &str) -> Kind {
    if let Some(path) = as_path(text, base) {
        let real = real_path(&path);
        let either = |is: &dyn Fn(&Path) -> bool| is(&path) || real.as_deref().is_some_and(is);
        // A sentence that ends in a secret file's name only mentions it.
        let is_sentence = text.trim().contains(char::is_whitespace)
            && Path::new(text.trim()).is_relative()
            && !path.exists();
        if !is_sentence && either(&is_secret_path) {
            return Kind::Secret;
        }
        if either(&|path| sandbox.in_home(path)) {
            return Kind::Named;
        }
    }
    let mentions_home = !home_text.is_empty() && plain_text(text).contains(home_text);
    let mut words = text
        .split(|c: char| c.is_whitespace() || "\"'`,;()[]{}<>|=&?#:".contains(c))
        .map(|word| word.trim_start_matches(['/', '\\']).trim_end_matches('.'))
        .filter(|word| !word.is_empty());
    if mentions_home || words.any(|word| is_secret_path(Path::new(word))) {
        Kind::Named
    } else {
        Kind::Fine
    }
}

/// A text as Windows compares paths: one kind of slash, never two of them, no case.
fn plain_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let c = if c == '/' { '\\' } else { c };
        if c != '\\' || !out.ends_with('\\') {
            out.extend(c.to_lowercase());
        }
    }
    out
}

/// Undoes `%2e` and the like; `None` for text that isn't UTF-8 afterwards.
pub(super) fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let digit = |at: usize| {
        bytes
            .get(at)
            .and_then(|b| char::from(*b).to_digit(16))
            .and_then(|d| u8::try_from(d).ok())
    };
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        match (byte, digit(at + 1), digit(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push(high * 16 + low);
                at += 3;
            }
            _ => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

fn without_prefix<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let start = text.get(..prefix.len())?;
    start
        .eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

/// The full path that a whole text names, if it can be one; what Windows would ignore or rewrite is undone.
fn as_path(text: &str, base: &Path) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() || text.contains(['\n', '\r', '\0']) || text.chars().count() > MAX_PATH_CHARS
    {
        return None;
    }
    let mut text = match without_prefix(text, "file:") {
        Some(rest) => {
            let rest = percent_decoded(rest)?.replace('/', "\\");
            let rest = rest.strip_prefix("\\\\").map_or(rest.clone(), |rest| {
                let (host, path) = rest.split_once('\\').unwrap_or((rest, ""));
                if host.is_empty() || is_this_pc(host) {
                    path.to_owned()
                } else {
                    format!("\\\\{rest}")
                }
            });
            // `file:///C:/x` leaves a slash before the drive.
            let bare = rest.trim_start_matches('\\');
            if has_drive(bare) {
                bare.to_owned()
            } else {
                rest
            }
        }
        None if text.contains("://") => return None,
        None => text.replace('/', "\\"),
    };
    for prefix in [r"\\?\UNC\", r"\\.\UNC\"] {
        if let Some(rest) = without_prefix(&text, prefix) {
            text = format!("\\\\{rest}");
        }
    }
    for prefix in [r"\\?\", r"\\.\", r"\??\"] {
        if let Some(rest) = without_prefix(&text, prefix) {
            text = rest.to_owned();
        }
    }
    if let Some(share) = text.strip_prefix(r"\\") {
        let (host, rest) = share.split_once('\\')?;
        let (share, rest) = rest.split_once('\\').unwrap_or((rest, ""));
        let mut letters = share.chars();
        let drive = match (letters.next(), letters.as_str()) {
            (Some(drive), "$") if drive.is_ascii_alphabetic() && is_this_pc(host) => drive,
            // Another computer's file: judged by its name alone.
            _ => {
                return Some(parts_onto(
                    PathBuf::from(format!(r"\\{host}\{share}\")),
                    rest,
                ));
            }
        };
        text = format!("{drive}:\\{rest}");
    }
    let path = if has_drive(&text) {
        let (drive, rest) = text.split_at(2);
        let same_drive = base
            .to_string_lossy()
            .get(..2)
            .is_some_and(|own| own.eq_ignore_ascii_case(drive));
        let from = if rest.starts_with('\\') || !same_drive {
            PathBuf::from(format!("{drive}\\"))
        } else {
            base.to_owned()
        };
        parts_onto(from, rest)
    } else if text.starts_with('\\') {
        parts_onto(base.ancestors().last()?.to_owned(), &text)
    } else {
        parts_onto(base.to_owned(), &text)
    };
    Some(path)
}

fn has_drive(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.next() == Some(':')
}

fn is_this_pc(host: &str) -> bool {
    let is_local = |ip: std::net::IpAddr| ip.is_loopback();
    host.eq_ignore_ascii_case("localhost")
        || host == "."
        || host.parse().is_ok_and(is_local)
        || host.eq_ignore_ascii_case("--1.ipv6-literal.net")
        || std::env::var("COMPUTERNAME").is_ok_and(|name| host.eq_ignore_ascii_case(&name))
}

/// Adds the parts of `rest`, with `..` followed, and without a stream's `:name` or the dots and spaces that Windows drops.
fn parts_onto(mut path: PathBuf, rest: &str) -> PathBuf {
    for part in rest.split('\\') {
        let part = part.split(':').next().unwrap_or_default();
        if part.trim() == ".." {
            path.pop();
            continue;
        }
        let part = part.trim_end_matches(['.', ' ']);
        if !part.is_empty() {
            path.push(part);
        }
    }
    path
}

/// Where the path leads once links and short names are followed; what doesn't exist yet hangs below its nearest folder. A remote path isn't opened.
fn real_path(path: &Path) -> Option<PathBuf> {
    if fsinfo::is_on_remote_drive(path) {
        return None;
    }
    let mut existing = path.to_owned();
    let mut missing = Vec::new();
    loop {
        let found = follow_path(&existing)
            .ok()
            .and_then(|path| fsinfo::final_path(&path).ok());
        if let Some(mut found) = found {
            found.extend(missing.iter().rev());
            return Some(found);
        }
        missing.push(existing.file_name()?.to_owned());
        if !existing.pop() {
            return None;
        }
    }
}
