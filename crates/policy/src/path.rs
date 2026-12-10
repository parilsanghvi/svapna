//! Path normalisation (A2, P5, I3, I4): lexical forms, Git Bash mounts, variables and the resolver.

use crate::context::Resolver;
use crate::model::PathProblem;

/// The most components a path may have; Windows' 32,767-character limit allows no real path more.
const MAX_COMPONENTS: usize = 256;
/// The most characters a path may have (Windows' long-path limit).
const MAX_CHARS: usize = 32_767;

/// A normalised absolute Windows path: a drive and its components, compared case-insensitively (A2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NormPath {
    comps: Vec<String>,
    keys: Vec<String>,
}

/// The comparison form of one component: lower-cased, trailing dots and spaces already stripped (H20).
fn key_of(comp: &str) -> String {
    comp.to_lowercase()
}

/// Whether `c` separates path components (forward and back slashes are equal).
pub(crate) const fn is_sep(c: char) -> bool {
    c == '\\' || c == '/'
}

/// A component as Windows stores it: trailing dots and spaces stripped.
fn trimmed(comp: &str) -> &str {
    comp.trim_end_matches([' ', '.'])
}

impl NormPath {
    /// The root of a drive, from its letter.
    pub(crate) fn drive(letter: char) -> Self {
        let comp = format!("{}:", letter.to_ascii_uppercase());
        Self {
            keys: vec![key_of(&comp)],
            comps: vec![comp],
        }
    }

    pub(crate) fn push(&mut self, comp: &str) {
        self.keys.push(key_of(comp));
        self.comps.push(comp.to_owned());
    }

    fn pop(&mut self) {
        if self.comps.len() > 1 {
            self.comps.pop();
            self.keys.pop();
        }
    }

    /// The first `k` components (`k` at least 1).
    pub(crate) fn prefix(&self, k: usize) -> Self {
        let k = k.clamp(1, self.comps.len());
        Self {
            comps: self.comps[..k].to_vec(),
            keys: self.keys[..k].to_vec(),
        }
    }

    pub(crate) fn comps(&self) -> &[String] {
        &self.comps
    }

    pub(crate) fn keys(&self) -> &[String] {
        &self.keys
    }

    pub(crate) fn len(&self) -> usize {
        self.comps.len()
    }

    /// The last component, or the drive for a root.
    pub(crate) fn name_key(&self) -> &str {
        self.keys.last().map_or("", String::as_str)
    }

    /// Whether `self` is `base` or inside it, component by component.
    pub(crate) fn starts_with(&self, base: &Self) -> bool {
        self.keys.len() >= base.keys.len() && self.keys[..base.keys.len()] == base.keys[..]
    }

    /// The components below `base`, when `self` is inside it.
    pub(crate) fn rel_keys(&self, base: &Self) -> Option<&[String]> {
        self.starts_with(base)
            .then(|| &self.keys[base.keys.len()..])
    }

    /// The displayed form, with back slashes: `C:\a\b`, or `C:\` for a root.
    pub(crate) fn display(&self) -> String {
        let mut out = String::new();
        out.push_str(&self.comps[0]);
        out.push('\\');
        out.push_str(&self.comps[1..].join("\\"));
        out
    }

    /// The form rules are written in, with forward slashes: `C:/a/b`.
    pub(crate) fn forward(&self) -> String {
        self.display().replace('\\', "/")
    }

    /// The components below `base`, as written, joined with forward slashes.
    pub(crate) fn rel_forward(&self, base: &Self) -> Option<String> {
        self.starts_with(base)
            .then(|| self.comps[base.comps.len()..].join("/"))
    }
}

/// DOS device names, which Windows opens as devices in any folder (P1.4 H15).
pub(crate) fn is_dos_device(component: &str) -> bool {
    let base = component
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches([' ', '.'])
        .to_uppercase();
    if matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let mut chars = base.chars();
    let head: String = chars.by_ref().take(3).collect();
    let tail: Vec<char> = chars.collect();
    (head == "COM" || head == "LPT")
        && matches!(tail.as_slice(), [c] if c.is_ascii_digit() || matches!(c, '\u{b9}' | '\u{b2}' | '\u{b3}'))
}

/// Parses a trusted absolute Windows path (a context folder or a resolver's final path).
pub(crate) fn parse_absolute(text: &str) -> Option<NormPath> {
    let mut s = text;
    for prefix in [r"\\?\", r"\??\", "//?/", "/??/"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
        }
    }
    let mut chars = s.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    if chars.next() != Some(':') {
        return None;
    }
    let rest = &s[2..];
    if !rest.is_empty() && !rest.starts_with(is_sep) {
        return None;
    }
    let mut path = NormPath::drive(letter);
    for comp in rest.split(is_sep) {
        match comp {
            "" | "." => {}
            ".." => path.pop(),
            other => {
                let t = trimmed(other);
                if !t.is_empty() {
                    path.push(t);
                }
            }
        }
    }
    Some(path)
}

/// Which shell's spelling a path text uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flavor {
    /// A file tool or PowerShell path: a leading single separator is root-relative.
    Windows,
    /// Git Bash raw text: a leading `/` is a POSIX path mapped through the mount table (I3).
    Bash,
    /// A Git Bash word after quote removal: as `Bash`, but `~` and `$` are literal (bash already expanded them).
    BashWord,
}

/// The folders path expansion needs, already parsed (I3, I4).
#[derive(Debug, Clone)]
pub(crate) struct PathEnv {
    /// `~`, `$HOME` and `${HOME}`.
    pub(crate) home: Option<NormPath>,
    /// `$USERPROFILE` and `%USERPROFILE%`.
    pub(crate) user_profile_var: Option<NormPath>,
    /// `/`.
    pub(crate) git_root: Option<NormPath>,
    /// Whether `/<letter>/` is a drive (I3).
    pub(crate) drives_at_root: bool,
    /// Mount points the engine can't map, as component keys (I3).
    pub(crate) unknown: Vec<Vec<String>>,
}

/// One component after the root: a name, or `..`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Part {
    Name(String),
    Up,
}

/// A path read lexically: its root and the components after it, `..` not yet applied.
#[derive(Debug, Clone)]
pub(crate) struct Lexical {
    root: NormPath,
    parts: Vec<Part>,
}

/// The variables a path may start with (I4).
#[derive(Debug, Clone, Copy)]
enum Var {
    Home,
    UserProfile,
}

/// A known variable or `~` at the start of `text`, and the text after it.
fn split_prefix(text: &str, shell_vars: bool) -> Result<Option<(Var, &str)>, PathProblem> {
    let ends_component = |rest: &str| rest.is_empty() || rest.starts_with(is_sep);
    if !shell_vars {
        return percent_prefix(text, ends_component);
    }
    if let Some(rest) = text.strip_prefix('~') {
        return if ends_component(rest) {
            Ok(Some((Var::Home, rest)))
        } else {
            Err(PathProblem::TildeUser)
        };
    }
    let exact: [(&str, Var); 4] = [
        ("${HOME}", Var::Home),
        ("${USERPROFILE}", Var::UserProfile),
        ("$HOME", Var::Home),
        ("$USERPROFILE", Var::UserProfile),
    ];
    for (name, var) in exact {
        if let Some(rest) = text.strip_prefix(name)
            && ends_component(rest)
        {
            return Ok(Some((var, rest)));
        }
    }
    let folded: [(&str, Var); 2] = [
        ("$env:USERPROFILE", Var::UserProfile),
        ("$env:HOME", Var::Home),
    ];
    for (name, var) in folded {
        if text.len() >= name.len()
            && text.is_char_boundary(name.len())
            && text[..name.len()].eq_ignore_ascii_case(name)
            && ends_component(&text[name.len()..])
        {
            return Ok(Some((var, &text[name.len()..])));
        }
    }
    percent_prefix(text, ends_component)
}

/// A Windows `%NAME%` at the start of `text`: `%USERPROFILE%` and `%HOME%` are known, any other is not.
fn percent_prefix(
    text: &str,
    ends_component: impl Fn(&str) -> bool,
) -> Result<Option<(Var, &str)>, PathProblem> {
    let Some(rest) = text.strip_prefix('%') else {
        return Ok(None);
    };
    let Some(end) = rest.find('%') else {
        return Ok(None);
    };
    let name = &rest[..end];
    let after = &rest[end + 1..];
    if end == 0
        || !ends_component(after)
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '(' | ')'))
    {
        return Ok(None);
    }
    if name.eq_ignore_ascii_case("USERPROFILE") {
        Ok(Some((Var::UserProfile, after)))
    } else if name.eq_ignore_ascii_case("HOME") {
        Ok(Some((Var::Home, after)))
    } else {
        Err(PathProblem::UnknownVariable)
    }
}

/// Splits `rest` into parts, refusing streams and DOS device names (P5).
fn push_parts(parts: &mut Vec<Part>, rest: &str) -> Result<(), PathProblem> {
    for comp in rest.split(is_sep) {
        match comp {
            "" | "." => {}
            ".." => parts.push(Part::Up),
            other => {
                if other.contains(':') {
                    return Err(PathProblem::Stream);
                }
                if is_dos_device(other) {
                    return Err(PathProblem::DosDevice);
                }
                let t = trimmed(other);
                if t.is_empty() {
                    return Err(PathProblem::Device);
                }
                parts.push(Part::Name(t.to_owned()));
            }
        }
        if parts.len() > MAX_COMPONENTS {
            return Err(PathProblem::TooLong);
        }
    }
    Ok(())
}

/// The component keys of a POSIX path as bash reads it, `..` applied lexically; `None` when a `..` climbs back to `/`, since bash would then pick another root than the engine (I3).
fn posix_keys(text: &str) -> Option<Vec<String>> {
    let mut keys: Vec<String> = Vec::new();
    for comp in text.split(is_sep) {
        match comp {
            "" | "." => {}
            ".." => {
                keys.pop();
                if keys.is_empty() {
                    return None;
                }
            }
            other => keys.push(key_of(trimmed(other))),
        }
    }
    Some(keys)
}

/// A POSIX mount point as component keys, for [`PathEnv::unknown`].
pub(crate) fn mount_keys(point: &str) -> Vec<String> {
    point
        .split(is_sep)
        .filter(|c| !c.is_empty() && *c != ".")
        .map(|c| key_of(trimmed(c)))
        .collect()
}

/// The root and remaining text of a POSIX path under the mount table (I3, P5).
fn posix_root<'a>(text: &'a str, env: &PathEnv) -> Result<(NormPath, &'a str), PathProblem> {
    let mut rest = text;
    loop {
        let stripped = rest.trim_start_matches('/');
        if let Some(after) = stripped.strip_prefix("..")
            && (after.is_empty() || after.starts_with('/'))
        {
            rest = after;
            continue;
        }
        if let Some(after) = stripped.strip_prefix('.')
            && (after.is_empty() || after.starts_with('/'))
        {
            rest = after;
            continue;
        }
        rest = stripped;
        break;
    }
    let keys = posix_keys(rest).ok_or(PathProblem::PosixSpecial)?;
    // A line mounting `/` leaves the drives mapped; an unreadable table turns them off with drives_at_root.
    let drive = env.drives_at_root
        && keys
            .first()
            .is_some_and(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_alphabetic());
    if env.unknown.iter().any(|m| {
        if m.is_empty() {
            !drive
        } else {
            keys.starts_with(m) || (!keys.is_empty() && m.starts_with(&keys))
        }
    }) {
        return Err(PathProblem::PosixSpecial);
    }
    let first_end = rest.find(is_sep).unwrap_or(rest.len());
    let first = &rest[..first_end];
    let after = &rest[first_end..];
    let git_root = || env.git_root.clone().ok_or(PathProblem::UnknownVariable);
    let mut chars = first.chars();
    if let (Some(letter), None) = (chars.next(), chars.next())
        && letter.is_ascii_alphabetic()
    {
        return if env.drives_at_root {
            Ok((NormPath::drive(letter), after))
        } else {
            Err(PathProblem::PosixSpecial)
        };
    }
    let lower = first.to_ascii_lowercase();
    match lower.as_str() {
        "proc" | "cygdrive" | "dev" | "tmp" => Err(PathProblem::PosixSpecial),
        _ => Ok((git_root()?, rest)),
    }
}

/// Reads a path lexically (A2 before the resolver): roots mapped, variables expanded, joined to `cwd`.
pub(crate) fn lexical(
    text: &str,
    flavor: Flavor,
    cwd: &NormPath,
    env: &PathEnv,
) -> Result<Lexical, PathProblem> {
    if text.chars().count() > MAX_CHARS {
        return Err(PathProblem::TooLong);
    }
    let (root, rest) = if let Some((var, rest)) = split_prefix(text, flavor != Flavor::BashWord)? {
        let value = match var {
            Var::Home => env.home.clone(),
            Var::UserProfile => env.user_profile_var.clone(),
        };
        (value.ok_or(PathProblem::UnknownVariable)?, rest)
    } else {
        let mut chars = text.chars();
        let c0 = chars.next();
        let c1 = chars.next();
        let c2 = chars.next();
        let c3 = chars.next();
        if c0.is_some_and(is_sep) && c1.is_some_and(is_sep) {
            return Err(if matches!(c2, Some('?' | '.')) && c3.is_none_or(is_sep) {
                PathProblem::Device
            } else {
                PathProblem::Unc
            });
        }
        if let Some(letter) = c0.filter(char::is_ascii_alphabetic)
            && c1 == Some(':')
        {
            if !c2.is_some_and(is_sep) {
                return Err(PathProblem::DriveRelative);
            }
            (NormPath::drive(letter), &text[2..])
        } else if c0 == Some('/') && flavor != Flavor::Windows {
            posix_root(text, env)?
        } else if c0.is_some_and(is_sep) {
            return Err(PathProblem::RootRelative);
        } else {
            (cwd.clone(), text)
        }
    };
    let mut parts = Vec::new();
    push_parts(&mut parts, rest)?;
    Ok(Lexical { root, parts })
}

impl Lexical {
    /// Applies `..` without the resolver (R4's raw-text reading).
    pub(crate) fn lexical_path(&self) -> Result<NormPath, PathProblem> {
        let mut path = self.root.clone();
        for part in &self.parts {
            match part {
                Part::Name(n) => path.push(n),
                Part::Up => {
                    if path.len() <= 1 {
                        return Err(PathProblem::AboveRoot);
                    }
                    path.pop();
                }
            }
        }
        Ok(path)
    }
}

/// A path resolved through the caller's resolver (A2).
#[derive(Debug, Clone)]
pub(crate) struct Resolved {
    /// The path as given, `..` applied, links not followed (W20).
    pub(crate) given: NormPath,
    /// The final path: the deepest existing ancestor's final path plus the components after it.
    pub(crate) final_path: NormPath,
    /// Whether the whole path exists.
    pub(crate) exists: bool,
    /// Whether it is an existing folder.
    pub(crate) is_folder: bool,
    /// Its hard-link count, 0 when it doesn't exist.
    pub(crate) hard_links: u32,
}

/// The string the resolver is asked about, with the end offset of each prefix.
fn resolver_text(path: &NormPath) -> (String, Vec<usize>) {
    let mut text = String::new();
    let mut ends = Vec::with_capacity(path.len());
    for (i, comp) in path.comps().iter().enumerate() {
        if i > 1 {
            text.push('\\');
        }
        text.push_str(comp);
        if i == 0 {
            text.push('\\');
        }
        ends.push(text.len());
    }
    (text, ends)
}

/// Whether a final path names a remote or device target rather than a drive.
fn looks_remote(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(is_sep) && chars.next().is_some_and(is_sep)
}

/// Resolves a lexical path (A2): `..` only when no link precedes it, then the deepest existing ancestor.
pub(crate) fn resolve(lex: &Lexical, resolver: &dyn Resolver) -> Result<Resolved, PathProblem> {
    let mut path = lex.root.clone();
    let mut checked = 1;
    for part in &lex.parts {
        match part {
            Part::Name(n) => path.push(n),
            Part::Up => {
                if path.len() <= 1 {
                    return Err(PathProblem::AboveRoot);
                }
                let (text, ends) = resolver_text(&path);
                for k in checked + 1..=path.len() {
                    let facts = resolver
                        .facts(&text[..ends[k - 1]])
                        .map_err(|_| PathProblem::ResolverError)?;
                    if facts.exists() && facts.is_link {
                        return Err(PathProblem::LinkBeforeDotDot);
                    }
                }
                path.pop();
                checked = path.len();
            }
        }
    }
    let (text, ends) = resolver_text(&path);
    for k in (1..=path.len()).rev() {
        let facts = resolver
            .facts(&text[..ends[k - 1]])
            .map_err(|_| PathProblem::ResolverError)?;
        if !facts.exists() {
            continue;
        }
        if facts.remote_link {
            return Err(PathProblem::RemoteLink);
        }
        let mut final_path = match facts.final_path.as_deref() {
            None => path.prefix(k),
            Some(f) => match parse_absolute(f) {
                Some(p) => p,
                None if looks_remote(f) => return Err(PathProblem::RemoteLink),
                None => return Err(PathProblem::ResolverError),
            },
        };
        for comp in &path.comps()[k..] {
            final_path.push(comp);
        }
        let whole = k == path.len();
        return Ok(Resolved {
            final_path,
            exists: whole,
            is_folder: whole && facts.is_folder(),
            hard_links: if whole { facts.hard_links } else { 0 },
            given: path,
        });
    }
    Ok(Resolved {
        final_path: path.clone(),
        given: path,
        exists: false,
        is_folder: false,
        hard_links: 0,
    })
}
