//! What no memory may hold: the values svapna was given, and private keys (M2 SE).

use std::borrow::Cow;

use crate::check::RedactionValues;

const PRIVATE_KEY: &str = "private key";

/// Each value to look for, as written and with LF line ends, under its name; never printed.
pub(super) struct Secrets<'a>(Vec<(&'a str, Cow<'a, str>)>);

impl<'a> Secrets<'a> {
    pub(super) fn new(values: &'a RedactionValues) -> Self {
        let mut all = Vec::new();
        for (name, value) in values.iter().filter(|(_, value)| !value.is_empty()) {
            all.push((name, Cow::Borrowed(value)));
            if value.contains("\r\n") {
                all.push((name, Cow::Owned(value.replace("\r\n", "\n"))));
            }
        }
        Self(all)
    }

    /// The names of what `text` holds, each once.
    pub(super) fn names_in(&self, text: &str) -> Vec<&'a str> {
        let mut names = Vec::new();
        for (name, value) in &self.0 {
            if !names.contains(name) && text.contains(&**value) {
                names.push(*name);
            }
        }
        if holds_private_key(text) {
            names.push(PRIVATE_KEY);
        }
        names
    }
}

/// SE4's opening line: `-----BEGIN [A-Z0-9 ]*PRIVATE KEY( BLOCK)?-----`.
fn holds_private_key(text: &str) -> bool {
    text.split("-----BEGIN ").skip(1).any(|rest| {
        let end = rest.find(|c: char| !matches!(c, 'A'..='Z' | '0'..='9' | ' '));
        let (kind, rest) = rest.split_at(end.unwrap_or(rest.len()));
        let kind = kind.strip_suffix(" BLOCK").unwrap_or(kind);
        kind.ends_with("PRIVATE KEY") && rest.starts_with("-----")
    })
}
