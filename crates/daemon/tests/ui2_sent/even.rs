//! Takes out of a request what differs from one run to the next: folders, ids, commits and how long a command ran.

use std::path::Path;

use crate::h::*;

/// Each text to replace, with what stands in for it.
#[derive(Default)]
pub struct Even {
    names: Vec<(String, String)>,
}

impl Even {
    /// A folder in every spelling a request can hold it in.
    pub fn folder(&mut self, dir: &Path, name: &str) {
        for dir in [dir.to_path_buf(), long(dir)] {
            let text = dir.display().to_string();
            for between in ["\\\\\\\\", "\\\\", "\\", "/"] {
                let spelled = text.replace('\\', between);
                self.names.push((spelled, name.to_owned()));
            }
        }
        self.names.push((posix(dir), name.to_owned()));
    }

    /// The last eight characters of a chat's id name its clone's folder.
    pub fn chat(&mut self, id: &str, name: &str) {
        self.names.push((id.to_owned(), format!("<{name}>")));
        let short = &id[id.len() - 8..];
        self.names.push((short.to_owned(), format!("<{name}>")));
    }

    /// A commit, whole or cut to any length git shows.
    pub fn commit(&mut self, hash: &str, name: &str) {
        for n in (7..=hash.len()).rev() {
            self.names.push((hash[..n].to_owned(), format!("<{name}>")));
        }
    }

    pub fn out(&self, text: &str) -> String {
        let mut names: Vec<_> = self.names.iter().collect();
        names.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
        let mut text = text.to_owned();
        for (from, to) in names {
            text = text.replace(from.as_str(), to);
        }
        seconds(&ids(&text))
    }
}

/// Whether an id in its 8-4-4-4-12 form starts here.
fn is_id(bytes: &[u8]) -> bool {
    bytes.len() >= 36
        && bytes[..36].iter().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => *b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// Every other id by its place among the text's ids.
fn ids(text: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        if is_id(&text.as_bytes()[at..]) {
            let id = &text[at..at + 36];
            let n = seen.iter().position(|s| *s == id).unwrap_or_else(|| {
                seen.push(id);
                seen.len() - 1
            });
            out.push_str(&format!("<id {n}>"));
            at += 36;
        } else {
            out.push(c);
            at += c.len_utf8();
        }
    }
    out
}

/// `12.3 s`, a command's time, as `0.0 s`.
fn seconds(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(dot) = rest.find('.') {
        let (before, after) = rest.split_at(dot);
        let whole = before.trim_end_matches(|c: char| c.is_ascii_digit());
        let tenth = after.as_bytes().get(1).is_some_and(u8::is_ascii_digit);
        if whole.len() < before.len() && tenth && after[2..].starts_with(" s") {
            out.push_str(whole);
            out.push_str("0.0 s");
            rest = &after[4..];
        } else {
            out.push_str(before);
            out.push('.');
            rest = &after[1..];
        }
    }
    out + rest
}

/// What the evening out itself must do, so that a difference it hides is a choice.
#[test]
fn u59_even() {
    let mut even = Even::default();
    even.commit("0123456789abcdef", "commit");
    let id = "3f2504e0-4f89-41d3-9a0c-0305e82c3301";
    let text = format!("ran 12.3 s, v1.2, 0.5 sheep {id} {id} at 01234567 é.");
    let want = "ran 0.0 s, v1.2, 0.0 sheep <id 0> <id 0> at <commit> é.";
    assert_eq!(even.out(&text), want);
}
