//! Whether one change undoes another, by their lines alone (V2.5 D2 GE6 to GE9, OV1).

use std::collections::HashSet;

use svapna_store::git::history::RepoPath;

use super::patch::{FileChange, Hunk};
use crate::labels::numbers::{SURE, TEXT};

/// One hunk of a task (GE6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskHunk {
    /// Its file.
    pub path: RepoPath,
    /// Whether the task made the file.
    pub created: bool,
    /// The lines.
    pub lines: Hunk<Vec<u8>>,
}

/// Where a commit undoes a hunk: its file, the hunk there, and where the old lines are back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    file: usize,
    hunk: usize,
    back_at: usize,
}

/// The hunks of a task that are compared; none for a path that isn't one svapna can ask about.
#[must_use]
pub fn task_hunks(files: &[FileChange<'_>]) -> Option<Vec<TaskHunk>> {
    let mut hunks = Vec::new();
    for file in files {
        let path = RepoPath::parse(std::str::from_utf8(&file.path).ok()?)?;
        for hunk in file.hunks.iter().filter(|hunk| changes_words(hunk)) {
            let kept = |lines: &[&[u8]]| lines.iter().map(|line| trimmed(line).to_vec()).collect();
            hunks.push(TaskHunk {
                path: path.clone(),
                created: file.created,
                lines: Hunk {
                    removed: kept(&hunk.removed),
                    added: kept(&hunk.added),
                },
            });
        }
    }
    Some(hunks)
}

/// Where a change undoes the hunk; `None` when it doesn't, or when more than one place fits (GE7).
#[must_use]
pub fn undoes(hunk: &TaskHunk, files: &[FileChange<'_>]) -> Option<Place> {
    let place = only_place(hunk, files)?;
    if !hunk.lines.removed.is_empty() {
        return Some(place);
    }
    let theirs = &files[place.file].hunks[place.hunk];
    let texts = |lines: &[&[u8]]| lines.iter().filter(|line| has_text(line)).count();
    let own = hunk
        .lines
        .added
        .iter()
        .filter(|line| has_text(line))
        .count();
    let others = texts(&theirs.removed) - own;
    (texts(&theirs.added) == 0 && (hunk.created || others <= own)).then_some(place)
}

/// Whether the hunk's lines alone are long enough to say that it was put back (GE8).
#[must_use]
pub fn is_sure(hunk: &TaskHunk) -> bool {
    letters_in(&hunk.lines.removed) >= SURE && letters_in(&hunk.lines.added) >= SURE
}

/// Whether each side of the whole task that has lines is long enough (GE9).
#[must_use]
pub fn is_sure_of_all(hunks: &[TaskHunk]) -> bool {
    let side = |of: fn(&TaskHunk) -> &Vec<Vec<u8>>| {
        let has_lines = hunks.iter().any(|hunk| !of(hunk).is_empty());
        let letters: usize = hunks.iter().map(|hunk| letters_in(of(hunk))).sum();
        !has_lines || letters >= SURE
    };
    !hunks.is_empty() && side(|hunk| &hunk.lines.removed) && side(|hunk| &hunk.lines.added)
}

/// Whether the commit, seen whole, put the lines of one of the task's new pieces somewhere else (GE9).
#[must_use]
pub fn moves(hunks: &[TaskHunk], files: &[FileChange<'_>]) -> bool {
    let mut back = HashSet::new();
    for hunk in hunks {
        if let Some(place) = only_place(hunk, files) {
            let lines = place.back_at..place.back_at + hunk.lines.removed.len();
            back.extend(lines.map(|line| (place.file, place.hunk, line)));
        }
    }
    let mut put = HashSet::new();
    for (file, change) in files.iter().enumerate() {
        for (hunk, lines) in change.hunks.iter().enumerate() {
            for (line, text) in lines.added.iter().enumerate() {
                if !back.contains(&(file, hunk, line)) {
                    put.insert(inner(text));
                }
            }
        }
    }
    hunks
        .iter()
        .filter(|hunk| hunk.lines.removed.is_empty())
        .any(|hunk| {
            let own = hunk.lines.added.iter().filter(|line| has_text(line));
            let (found, all) = own.fold((0, 0), |(found, all), line| {
                (found + usize::from(put.contains(inner(line))), all + 1)
            });
            all > 0 && found * 2 >= all
        })
}

/// Whether a later task took out a line with text that the earlier one had put there (OV1).
#[must_use]
pub fn overlaps(earlier: &[TaskHunk], later: &[TaskHunk]) -> bool {
    let put: HashSet<(&RepoPath, &[u8])> = earlier
        .iter()
        .flat_map(|hunk| hunk.lines.added.iter().map(|line| (&hunk.path, &**line)))
        .filter(|(_, line)| has_text(line))
        .collect();
    later.iter().any(|hunk| {
        let mut removed = hunk.lines.removed.iter();
        removed.any(|line| put.contains(&(&hunk.path, &**line)))
    })
}

fn only_place(hunk: &TaskHunk, files: &[FileChange<'_>]) -> Option<Place> {
    let mut found = None;
    let on_path = files.iter().enumerate();
    for (file, change) in on_path.filter(|(_, f)| f.path == hunk.path.as_str().as_bytes()) {
        for (at, theirs) in change.hunks.iter().enumerate() {
            let gone = first_two(&hunk.lines.added, &theirs.removed);
            let back = first_two(&hunk.lines.removed, &theirs.added);
            let (Some(_), Some(back_at)) = (gone[0], back[0]) else {
                continue;
            };
            if gone[1].is_some() || back[1].is_some() || found.is_some() {
                return None;
            }
            found = Some(Place {
                file,
                hunk: at,
                back_at,
            });
        }
    }
    found
}

/// The first two places where `lines` stand in a row in `text`, in one pass; no lines stand once, at the start.
fn first_two(lines: &[Vec<u8>], text: &[&[u8]]) -> [Option<usize>; 2] {
    if lines.is_empty() {
        return [Some(0), None];
    }
    let mut falls = vec![0; lines.len()];
    let mut same = 0;
    for at in 1..lines.len() {
        while same > 0 && lines[at] != lines[same] {
            same = falls[same - 1];
        }
        same += usize::from(lines[at] == lines[same]);
        falls[at] = same;
    }
    let mut found = [None; 2];
    let mut same = 0;
    for (at, line) in text.iter().enumerate() {
        let line = trimmed(line);
        while same > 0 && (same == lines.len() || line != lines[same]) {
            same = falls[same - 1];
        }
        same += usize::from(line == lines[same]);
        if same == lines.len() {
            let start = at + 1 - same;
            if found[0].is_some() {
                found[1] = Some(start);
                break;
            }
            found[0] = Some(start);
        }
    }
    found
}

/// Whether more than spaces, tabs and line ends changed (GE6).
fn changes_words(hunk: &Hunk<&[u8]>) -> bool {
    let words = |lines: &[&[u8]]| -> Vec<u8> {
        let bytes = lines.iter().flat_map(|line| line.iter().copied());
        bytes
            .filter(|b| !matches!(b, b' ' | b'\t' | b'\r'))
            .collect()
    };
    words(&hunk.removed) != words(&hunk.added)
}

/// Without the spaces, tabs and CR at its end (GE6).
fn trimmed(line: &[u8]) -> &[u8] {
    let end = line
        .iter()
        .rposition(|b| !matches!(b, b' ' | b'\t' | b'\r'));
    &line[..end.map_or(0, |end| end + 1)]
}

/// Without the spaces and tabs at either end (GE9).
fn inner(line: &[u8]) -> &[u8] {
    let line = trimmed(line);
    let start = line.iter().position(|b| !matches!(b, b' ' | b'\t'));
    &line[start.unwrap_or(line.len())..]
}

fn letters(line: &[u8]) -> usize {
    let text = String::from_utf8_lossy(line);
    text.chars().filter(|c| c.is_alphanumeric()).count()
}

fn letters_in(lines: &[Vec<u8>]) -> usize {
    lines.iter().map(|line| letters(line)).sum()
}

fn has_text(line: impl AsRef<[u8]>) -> bool {
    letters(line.as_ref()) >= TEXT
}
