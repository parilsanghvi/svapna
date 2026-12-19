//! Edits a project config's text by replacing only the bytes of what changed (O1 W6).

use std::ops::Range;

use svapna_protocol::{ProjectCheck, ProjectConfig};
use toml_edit::{ArrayOfTables, Document, DocumentMut, InlineTable, Item, Table, Value as Toml};

use super::file::{ATTRIBUTES, FIELDS, attribute_value, field_value, new_table};

/// A check list's name, `test` or `constraint`.
type List = &'static str;

/// The line break new lines get: the file's usual one, LF in a file with none (W2, Z12).
fn usual_line_break(text: &str) -> &'static str {
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count() - crlf;
    if crlf > 0 && crlf >= lf { "\r\n" } else { "\n" }
}

/// The start of the line after the one holding byte `at`.
fn next_line(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i + 1)
}

/// The end of the last value set directly in `table`, dotted keys included.
fn last_value_end(table: &Table) -> Option<usize> {
    table
        .iter()
        .filter_map(|(_, item)| match item {
            Item::Value(value) => value.span().map(|s| s.end),
            Item::Table(t) if t.is_dotted() => last_value_end(t),
            _ => None,
        })
        .max()
}

/// The end of the comment block the text opens with, 0 without one.
fn opening_comments_end(text: &str) -> usize {
    let mut at = 0;
    let mut end = 0;
    for line in text.split_inclusive('\n') {
        at += line.len();
        if line.trim_start().starts_with('#') {
            end = at;
        } else if end > 0 || !line.trim().is_empty() {
            break;
        }
    }
    end
}

/// Where the line after `table`'s header and own keys starts; for a root with no key, where its first one goes (Z26).
fn body_end(text: &str, table: &Table) -> usize {
    let header = table.span().map_or(0, |s| s.end);
    match last_value_end(table).unwrap_or(0).max(header) {
        0 => opening_comments_end(text),
        end => next_line(text, end),
    }
}

/// Replaces byte ranges that don't overlap.
fn splice(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(range, _)| range.start);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (range, with) in edits {
        out.push_str(&text[at..range.start]);
        out.push_str(&with);
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}

/// Queues `values` for `table`: a key it has is replaced in place, a missing one goes on its own line after the table's last key.
fn set_values(
    text: &str,
    table: &Table,
    values: &[(&str, String)],
    line_break: &str,
    edits: &mut Vec<(Range<usize>, String)>,
) -> Option<()> {
    let mut added = String::new();
    for (key, value) in values {
        let value = value.replace('\n', line_break);
        match table.get(key) {
            Some(item) => edits.push((item.span()?, value)),
            None => added.extend([key, " = ", value.as_str(), line_break]),
        }
    }
    if !added.is_empty() {
        let at = body_end(text, table);
        if at > 0 && !text[..at].ends_with('\n') {
            added.insert_str(0, line_break);
        }
        edits.push((at..at, added));
    }
    Some(())
}

fn find<'a>(checks: &'a [ProjectCheck], name: &str) -> Option<&'a ProjectCheck> {
    checks.iter().find(|c| c.name == name)
}

/// Changes the fields and the kept checks' attributes; the check lists keep their tables and order.
fn edit_values(
    text: &str,
    old: &ProjectConfig,
    new: &ProjectConfig,
    line_break: &str,
) -> Option<String> {
    let doc = Document::parse(text).ok()?;
    let root = doc.as_table();
    let mut edits = Vec::new();
    let values: Vec<_> = FIELDS
        .into_iter()
        .map(|field| (field, field_value(new, field)))
        .filter(|(field, value)| *value != field_value(old, field))
        .collect();
    set_values(text, root, &values, line_break, &mut edits)?;
    for (list, old, new) in [
        ("test", &old.test, &new.test),
        ("constraint", &old.constraint, &new.constraint),
    ] {
        let Some(Item::ArrayOfTables(tables)) = root.get(list) else {
            continue;
        };
        for (table, old) in tables.iter().zip(old) {
            let Some(new) = find(new, &old.name) else {
                continue;
            };
            let values: Vec<_> = ATTRIBUTES
                .into_iter()
                .map(|attribute| (attribute, attribute_value(new, attribute)))
                .filter(|(attribute, value)| *value != attribute_value(old, attribute))
                .collect();
            set_values(text, table, &values, line_break, &mut edits)?;
        }
    }
    Some(splice(text, edits))
}

/// One table header with its own keys and the comments above it.
struct Section {
    start: usize,
    end: usize,
    /// The check it belongs to: the list, and the check's place in it.
    owner: Option<(List, usize)>,
    /// Whether it is the check's own table, not one nested in it.
    opens: bool,
}

fn collect_sections(
    text: &str,
    table: &Table,
    is_root: bool,
    owner: Option<(List, usize)>,
    out: &mut Vec<Section>,
) {
    let section = |t: &Table, owner, opens| Section {
        start: t.span().map_or(0, |s| s.start),
        end: body_end(text, t),
        owner,
        opens,
    };
    for (key, item) in table {
        match item {
            Item::Table(t) => {
                if !t.is_dotted() && !t.is_implicit() {
                    out.push(section(t, owner, false));
                }
                collect_sections(text, t, false, owner, out);
            }
            Item::ArrayOfTables(tables) => {
                let list = ["test", "constraint"]
                    .into_iter()
                    .find(|list| is_root && *list == key);
                for (i, t) in tables.iter().enumerate() {
                    let owner = list.map(|l| (l, i)).or(owner);
                    out.push(section(t, owner, list.is_some()));
                    collect_sections(text, t, false, owner, out);
                }
            }
            _ => {}
        }
    }
}

/// The file's sections in text order, each from the end of the one before.
fn sections(text: &str, root: &Table) -> Vec<Section> {
    let mut out = Vec::new();
    collect_sections(text, root, true, None, &mut out);
    out.sort_by_key(|s| s.start);
    let mut start = body_end(text, root);
    for section in &mut out {
        section.start = start;
        start = section.end;
    }
    out
}

/// A kept check of an inline array as a table of its own, its unknown keys kept.
fn table_of_inline(
    list: List,
    inline: &InlineTable,
    old: &ProjectCheck,
    new: &ProjectCheck,
) -> Option<String> {
    let mut table = inline.clone().into_table();
    for attribute in ATTRIBUTES {
        let value = attribute_value(new, attribute);
        if value != attribute_value(old, attribute) {
            table.insert(attribute, Item::Value(value.parse::<Toml>().ok()?));
        }
    }
    table.fmt();
    let mut tables = ArrayOfTables::new();
    tables.push(table);
    let mut doc = DocumentMut::new();
    doc.insert(list, Item::ArrayOfTables(tables));
    Some(format!("\n{}", doc.to_string().trim_start_matches('\n')))
}

/// The text of each old check's tables, empty for a check of an inline array that isn't kept.
fn check_texts(
    text: &str,
    list: List,
    old: &[ProjectCheck],
    new: &[ProjectCheck],
    line_break: &str,
) -> Option<Vec<String>> {
    let doc = text.parse::<DocumentMut>().ok()?;
    if let Some(array) = doc.get(list).and_then(Item::as_array) {
        return array
            .iter()
            .zip(old)
            .map(|(value, old)| match find(new, &old.name) {
                Some(new) => table_of_inline(list, value.as_inline_table()?, old, new)
                    .map(|t| t.replace('\n', line_break)),
                None => Some(String::new()),
            })
            .collect();
    }
    let mut out = vec![String::new(); old.len()];
    let doc = Document::parse(text).ok()?;
    for section in sections(text, doc.as_table()) {
        if let Some((owner, i)) = section.owner
            && owner == list
        {
            out.get_mut(i)?.push_str(&text[section.start..section.end]);
        }
    }
    Some(out)
}

/// Removes an inline array's key; a comment after it stays, on a line of its own.
fn without_key(text: &str, root: &Table, key: &str) -> Option<String> {
    let start = root.key(key)?.span()?.start;
    let start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let value_end = root.get(key)?.span()?.end;
    let line_end = next_line(text, value_end);
    let comment = text[value_end..line_end].trim_start();
    Some(splice(
        text,
        vec![(start..line_end - comment.len(), String::new())],
    ))
}

/// Writes a list's checks in the order sent; every kept check moves with its whole text.
fn edit_list(
    text: &str,
    list: List,
    old: &[ProjectCheck],
    new: &[ProjectCheck],
    line_break: &str,
) -> Option<String> {
    let mut text = text.to_owned();
    if !text.ends_with('\n') {
        text.push_str(line_break);
    }
    let mut texts = check_texts(&text, list, old, new, line_break)?;
    let doc = Document::parse(text.as_str()).ok()?;
    if doc.get(list).is_some_and(Item::is_value) {
        if new.is_empty() {
            let span = doc.get(list)?.span()?;
            return Some(splice(&text, vec![(span, "[]".to_owned())]));
        }
        text = without_key(&text, doc.as_table(), list)?;
    }
    let mut wanted = new.iter().map(|check| {
        old.iter().position(|o| o.name == check.name).map_or_else(
            || new_table(list, check).replace('\n', line_break),
            |i| std::mem::take(&mut texts[i]),
        )
    });
    let doc = Document::parse(text.as_str()).ok()?;
    let sections = sections(&text, doc.as_table());
    let owned_by = |s: &Section, list: List| s.owner.is_some_and(|(owner, _)| owner == list);
    let last_slot = sections.iter().rposition(|s| s.opens && owned_by(s, list));
    let constraints = sections
        .iter()
        .position(|s| list == "test" && last_slot.is_none() && owned_by(s, "constraint"));
    let top = body_end(&text, doc.as_table());
    let mut out = text[..top].to_owned();
    if new.is_empty() {
        out.extend([list, " = []", line_break]);
    }
    for (i, section) in sections.iter().enumerate() {
        if constraints == Some(i) || last_slot == Some(i) {
            out.extend(wanted.by_ref());
        } else if section.opens && owned_by(section, list) {
            out.extend(wanted.next());
        }
        if !owned_by(section, list) {
            out.push_str(&text[section.start..section.end]);
        }
    }
    out.extend(wanted);
    out.push_str(&text[sections.last().map_or(top, |s| s.end)..]);
    Some(out)
}

fn names(checks: &[ProjectCheck]) -> Vec<&str> {
    checks.iter().map(|c| c.name.as_str()).collect()
}

/// The text, which holds `old`, changed to hold `new`; the caller checks that it reads back as `new`.
pub(super) fn edit(text: &str, old: &ProjectConfig, new: &ProjectConfig) -> Option<String> {
    let line_break = usual_line_break(text);
    let mut text = edit_values(text, old, new, line_break)?;
    for (list, old, new) in [
        ("test", &old.test, &new.test),
        ("constraint", &old.constraint, &new.constraint),
    ] {
        let has_tables = Document::parse(text.as_str())
            .ok()?
            .get(list)
            .is_some_and(Item::is_array_of_tables);
        let unchanged = if has_tables {
            names(old) == names(new)
        } else {
            old == new
        };
        if !unchanged {
            text = edit_list(&text, list, old, new, line_break)?;
        }
    }
    Some(text)
}
