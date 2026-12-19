//! Gitignore-style path globs (R2), matched case-insensitively against normalised paths.

use std::str::Chars;

use crate::path::{NormPath, is_sep};

/// What a pattern is anchored to (R2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Base {
    Workspace,
    Profile,
    Drive(char),
}

/// One token of a component pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Lit(char),
    Star,
    One,
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

/// One component of a pattern: `**`, or a component glob.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seg {
    Any,
    Pat(Vec<Tok>),
}

/// A compiled path pattern.
#[derive(Debug, Clone)]
pub(crate) struct Glob {
    base: Base,
    explicit_anchor: bool,
    segs: Vec<Seg>,
    dir_only: bool,
    literal: bool,
}

/// The folders relative patterns are anchored to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bases<'a> {
    pub(crate) workspace: &'a NormPath,
    pub(crate) profile: &'a NormPath,
}

/// A pattern that does not compile (R6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GlobError;

/// Parses a bracket class starting after its `[`; returns the token and the index after its `]`.
fn parse_class(chars: &[char], start: usize) -> Result<(Tok, usize), GlobError> {
    let mut i = start;
    let negated = matches!(chars.get(i), Some('!' | '^'));
    if negated {
        i += 1;
    }
    let mut ranges = Vec::new();
    let mut first = true;
    loop {
        let c = *chars.get(i).ok_or(GlobError)?;
        if c == ']' && !first {
            i += 1;
            break;
        }
        first = false;
        if chars.get(i + 1) == Some(&'-') && chars.get(i + 2).is_some_and(|d| *d != ']') {
            let d = chars[i + 2];
            ranges.push((lower(c), lower(d)));
            i += 3;
        } else {
            ranges.push((lower(c), lower(c)));
            i += 1;
        }
    }
    if !negated && ranges.len() == 1 && ranges[0].0 == ranges[0].1 {
        return Ok((Tok::Lit(ranges[0].0), i));
    }
    Ok((Tok::Class { negated, ranges }, i))
}

/// The lower-case form of one character, as path keys use.
fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Parses one component pattern.
fn parse_component(text: &str) -> Result<Vec<Tok>, GlobError> {
    let chars: Vec<char> = text.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '*' => {
                if toks.last() != Some(&Tok::Star) {
                    toks.push(Tok::Star);
                }
                i += 1;
            }
            '?' => {
                toks.push(Tok::One);
                i += 1;
            }
            '[' => {
                let (tok, next) = parse_class(&chars, i + 1)?;
                toks.push(tok);
                i = next;
            }
            c => {
                toks.push(Tok::Lit(lower(c)));
                i += 1;
            }
        }
    }
    Ok(toks)
}

/// Whether one token matches one character.
fn tok_matches(tok: &Tok, c: char) -> bool {
    match tok {
        Tok::Lit(l) => *l == c,
        Tok::Star | Tok::One => true,
        Tok::Class { negated, ranges } => {
            ranges.iter().any(|(a, b)| *a <= c && c <= *b) != *negated
        }
    }
}

/// Whether a component pattern matches a whole component key, with single-point backtracking on `*`.
fn component_matches(toks: &[Tok], key: &str) -> bool {
    let mut rest = key.chars();
    let mut t = 0;
    let mut star: Option<(usize, Chars<'_>)> = None;
    while let Some(c) = rest.clone().next() {
        if toks.get(t) == Some(&Tok::Star) {
            t += 1;
            star = Some((t, rest.clone()));
        } else if toks.get(t).is_some_and(|tok| tok_matches(tok, c)) {
            t += 1;
            rest.next();
        } else if let Some((after_star, from)) = &mut star {
            from.next();
            rest = from.clone();
            t = *after_star;
        } else {
            return false;
        }
    }
    toks[t..].iter().all(|tok| *tok == Tok::Star)
}

/// Fills `row` so that `row[k]` says whether all of `segs` match `rel[..k]`.
fn fill_prefix_matches(segs: &[Seg], rel: &[String], row: &mut Vec<bool>) {
    row.clear();
    row.resize(rel.len() + 1, false);
    row[0] = true;
    for seg in segs {
        match seg {
            Seg::Any => {
                for j in 1..row.len() {
                    row[j] |= row[j - 1];
                }
            }
            Seg::Pat(toks) => {
                for j in (0..rel.len()).rev() {
                    row[j + 1] = row[j] && component_matches(toks, &rel[j]);
                }
                row[0] = false;
            }
        }
    }
}

/// Whether `text` is a glob a project config may hold: one that compiles and stays below the clone root (O1 C4, C5).
#[must_use]
pub fn validate_repo_glob(text: &str) -> bool {
    let body = text.strip_prefix(is_sep).unwrap_or(text);
    let body = body.strip_suffix(is_sep).unwrap_or(body);
    text.trim() == text
        && !text.contains(':')
        && !text.chars().any(|c| c.is_control() && c != '\t')
        && text.split(is_sep).next() != Some("~")
        && body.split(is_sep).all(|comp| !comp.is_empty())
        && body.split(is_sep).any(|comp| comp != ".")
        && Glob::compile(text).is_ok()
}

impl Glob {
    /// Compiles a pattern; an empty one, a `!` negation, an unclosed `[` or a `..` component does not compile.
    pub(crate) fn compile(text: &str) -> Result<Self, GlobError> {
        if text.is_empty() || text.starts_with('!') {
            return Err(GlobError);
        }
        let mut chars = text.chars();
        let c0 = chars.next();
        let c1 = chars.next();
        let c2 = chars.next();
        let (base, explicit_anchor, rest) = if c0 == Some('~') && c1.is_none_or(is_sep) {
            (Base::Profile, true, text.get(2..).unwrap_or(""))
        } else if let Some(letter) = c0.filter(char::is_ascii_alphabetic)
            && c1 == Some(':')
            && c2.is_none_or(is_sep)
        {
            (
                Base::Drive(letter.to_ascii_uppercase()),
                true,
                text.get(2..).unwrap_or(""),
            )
        } else if c0.is_some_and(is_sep) {
            (Base::Workspace, true, text.trim_start_matches(is_sep))
        } else {
            (Base::Workspace, false, text)
        };
        let dir_only = rest.ends_with(is_sep);
        let body = rest.trim_end_matches(is_sep);
        let anchored = explicit_anchor || body.contains(is_sep);
        let mut segs = Vec::new();
        for comp in body.split(is_sep) {
            match comp {
                "" | "." => {}
                ".." => return Err(GlobError),
                "**" => segs.push(Seg::Any),
                other => {
                    let t = other.trim_end_matches([' ', '.']);
                    if t.is_empty() {
                        return Err(GlobError);
                    }
                    segs.push(Seg::Pat(parse_component(t)?));
                }
            }
        }
        if segs.is_empty() && !explicit_anchor {
            return Err(GlobError);
        }
        if !anchored {
            segs.insert(0, Seg::Any);
        }
        let literal = segs.iter().all(|s| match s {
            Seg::Any => false,
            Seg::Pat(toks) => toks.iter().all(|t| matches!(t, Tok::Lit(_))),
        });
        Ok(Self {
            base,
            explicit_anchor,
            segs,
            dir_only,
            literal,
        })
    }

    /// Whether this is an anchored literal pattern, the only kind that unblocks a secret (W5).
    pub(crate) fn is_anchored_literal(&self) -> bool {
        self.literal && self.explicit_anchor
    }

    /// The components of `path` below this pattern's base, if it is inside it.
    fn relative<'p>(&self, path: &'p NormPath, bases: Bases<'_>) -> Option<&'p [String]> {
        match self.base {
            Base::Workspace => path.rel_keys(bases.workspace),
            Base::Profile => path.rel_keys(bases.profile),
            Base::Drive(letter) => path.rel_keys(&NormPath::drive(letter)),
        }
    }

    /// Whether the pattern matches a folder or every file below it; a last component that is a lone `*` counts as `**` (O2 I2).
    pub(crate) fn matches_folder(&self, rel: &[String], row: &mut Vec<bool>) -> bool {
        if self.matches_below(rel, Some(true), row) {
            return true;
        }
        let [above @ .., Seg::Pat(last)] = self.segs.as_slice() else {
            return false;
        };
        if self.dir_only || last.as_slice() != [Tok::Star] {
            return false;
        }
        fill_prefix_matches(above, rel, row);
        row[rel.len()]
    }

    /// For each prefix length `k` of `rel`, whether the whole pattern matches `rel[..k]`.
    fn prefix_matches(&self, rel: &[String]) -> Vec<bool> {
        let mut row = Vec::new();
        fill_prefix_matches(&self.segs, rel, &mut row);
        row
    }

    /// Whether the pattern matches `path` or a folder above it; an unknown `is_folder` counts as a folder.
    pub(crate) fn matches(
        &self,
        path: &NormPath,
        bases: Bases<'_>,
        is_folder: Option<bool>,
    ) -> bool {
        self.relative(path, bases)
            .is_some_and(|rel| self.matches_below(rel, is_folder, &mut Vec::new()))
    }

    /// As [`Self::matches`], for the component keys below the base; `row` is scratch space to reuse between calls.
    pub(crate) fn matches_below(
        &self,
        rel: &[String],
        is_folder: Option<bool>,
        row: &mut Vec<bool>,
    ) -> bool {
        fill_prefix_matches(&self.segs, rel, row);
        let n = rel.len();
        row[..n].iter().any(|m| *m) || (row[n] && (!self.dir_only || is_folder != Some(false)))
    }

    /// Whether an allow rule covers `path`; an anchored literal also covers what is under it only when it names an existing folder (R2, L3).
    pub(crate) fn allows(
        &self,
        path: &NormPath,
        bases: Bases<'_>,
        is_folder: bool,
        existing_folder: impl Fn(&NormPath) -> bool,
    ) -> bool {
        if !self.is_anchored_literal() || self.dir_only {
            return self.matches(path, bases, Some(is_folder));
        }
        let Some(rel) = self.relative(path, bases) else {
            return false;
        };
        let m = self.segs.len();
        if rel.len() < m || !self.prefix_matches(rel)[m] {
            return false;
        }
        rel.len() == m || existing_folder(&path.prefix(path.len() - rel.len() + m))
    }

    /// Whether an anchored literal pattern names exactly `path` (W5).
    pub(crate) fn names_exactly(&self, path: &NormPath, bases: Bases<'_>, is_folder: bool) -> bool {
        if !self.is_anchored_literal() {
            return false;
        }
        let Some(rel) = self.relative(path, bases) else {
            return false;
        };
        self.prefix_matches(rel)[rel.len()] && (!self.dir_only || is_folder)
    }
}
