//! Auto's scripts: the `KnownRun` predicate that holds what it hashes, the prompt's script views, and pins (A3 S1 to S7).

use std::fs::File;
use std::io::Read;
use std::path::{Component, Path};
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use svapna_policy::KnownRun;
use svapna_protocol::{DiffAgainst, DiffEntry, ScriptPin, ScriptView, Unheld};

use super::AutoSeams;

/// The largest file held and hashed (A3 S1).
pub const MAX_HELD: u64 = 64 * 1024 * 1024;
/// The largest script shown as text (A3 S6, P1.4 R1).
pub const MAX_TEXT: usize = 10 * 1024 * 1024;
/// A view's cut, in entries or lines (A3 S6).
pub const VIEW_LINES: usize = 400;
/// A view's cut, in UTF-8 bytes (A3 S6).
pub const VIEW_BYTES: usize = 32 * 1024;
/// The context lines around each change (A3 S6).
const CONTEXT: usize = 3;
/// Above this many cells the middle of a diff shows as all deleted, then all added.
const MAX_DIFF_CELLS: usize = 4_000_000;

/// The blob ids the script checks need (A3 S3, S4).
pub trait Hasher: Send + Sync {
    /// S3's filtered blob id of `bytes` at workspace-relative `rel`.
    fn filtered(&self, rel: &str, bytes: &[u8]) -> Option<String>;
    /// S3's raw blob id of `bytes`.
    fn raw(&self, bytes: &[u8]) -> Option<String>;
    /// The blob at `rel` in the chat's baseline commit.
    fn baseline(&self, rel: &str) -> Option<String>;
    /// A blob's bytes.
    fn blob_text(&self, blob: &str) -> Option<Vec<u8>>;
}

/// What the predicate found for one run file (A3 S1, S2).
#[derive(Debug)]
pub enum FileState {
    /// Held open with read sharing only, its bytes read through the handle.
    Held {
        /// The bytes that will run.
        bytes: Vec<u8>,
        /// The held handle; dropping it lets the file change again.
        file: File,
    },
    /// Can't be held, for this reason.
    Unheld(Unheld),
    /// Another process has it open for writing; its bytes as read without the hold (S4).
    Busy {
        /// The bytes, when they could be read.
        bytes: Option<Vec<u8>>,
    },
}

/// One run file's facts (A3 S1).
#[derive(Debug)]
pub struct RunFile {
    /// The normalised final path, as the engine reports it.
    pub path: String,
    /// The workspace-relative path with forward slashes, when inside.
    pub rel: Option<String>,
    /// Held, unheld or busy.
    pub state: FileState,
    /// S3's filtered blob id, for held or busy bytes.
    pub filtered: Option<String>,
    /// The predicate's answer.
    pub known: bool,
}

impl RunFile {
    /// The unheld kind, if any.
    #[must_use]
    pub fn unheld(&self) -> Option<Unheld> {
        match self.state {
            FileState::Unheld(kind) => Some(kind),
            _ => None,
        }
    }

    /// Whether it is held now.
    #[must_use]
    pub fn is_held(&self) -> bool {
        matches!(self.state, FileState::Held { .. })
    }

    fn bytes(&self) -> Option<&[u8]> {
        match &self.state {
            FileState::Held { bytes, .. } | FileState::Busy { bytes: Some(bytes) } => Some(bytes),
            _ => None,
        }
    }
}

fn strip_verbatim(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

/// The workspace-relative path of a normalised path, forward slashes, when it lies inside `workspace` (A3 S5).
#[must_use]
pub fn relative(path: &str, workspace: &str) -> Option<String> {
    let key = |c: Component<'_>| c.as_os_str().to_string_lossy().to_lowercase();
    let mut full = Path::new(path).components();
    for base in Path::new(workspace).components() {
        if key(full.next()?) != key(base) {
            return None;
        }
    }
    let rest: Vec<String> = full
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!rest.is_empty()).then(|| rest.join("/"))
}

/// A file's bytes, read only up to the held cap (S2); `None` past it or on any error.
fn read_capped(path: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_HELD + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (u64::try_from(bytes.len()).unwrap_or(u64::MAX) <= MAX_HELD).then_some(bytes)
}

/// Opens and classifies one file as S2 says, holding it when it can.
#[must_use]
pub fn hold_file(path: &str, seams: &AutoSeams) -> FileState {
    if let Some(gate) = &seams.before_open {
        gate(Path::new(path));
    }
    if let Some(io) = &seams.io {
        io.opens.fetch_add(1, Ordering::Relaxed);
    }
    let opened = match svapna_winsys::fsinfo::hold(Path::new(path)) {
        Ok(opened) => opened,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return FileState::Unheld(Unheld::Missing);
        }
        Err(_) => {
            return match svapna_winsys::fsinfo::entry_info(Path::new(path)) {
                Err(_) => FileState::Unheld(Unheld::Missing),
                Ok(info) if info.is_directory() => FileState::Unheld(Unheld::Folder),
                Ok(info) if info.is_reparse_point() => FileState::Unheld(Unheld::Link),
                Ok(info) if info.is_hard_linked() => FileState::Unheld(Unheld::MultiLink),
                Ok(info) if info.size > MAX_HELD => FileState::Unheld(Unheld::TooLarge),
                Ok(_) => FileState::Busy {
                    bytes: read_capped(path),
                },
            };
        }
    };
    #[cfg(feature = "test-support")]
    crate::seams::held(Path::new(path));
    let info = opened.info;
    if info.is_directory() {
        return FileState::Unheld(Unheld::Folder);
    }
    if info.is_reparse_point() || !strip_verbatim(&opened.final_path).eq_ignore_ascii_case(path) {
        return FileState::Unheld(Unheld::Link);
    }
    if info.links > 1 {
        return FileState::Unheld(Unheld::MultiLink);
    }
    if info.size > MAX_HELD {
        return FileState::Unheld(Unheld::TooLarge);
    }
    let file = opened.file;
    let mut bytes = Vec::new();
    if (&file).take(MAX_HELD + 1).read_to_end(&mut bytes).is_err() {
        return FileState::Busy { bytes: None };
    }
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_HELD {
        return FileState::Unheld(Unheld::TooLarge);
    }
    FileState::Held { bytes, file }
}

/// S4: known when the baseline blob at the path equals the filtered hash, or, only when that misses, the raw hash; or a pin of this chat holds that path and filtered blob.
#[must_use]
pub fn is_known(
    rel: &str,
    filtered: Option<&str>,
    raw: impl FnOnce() -> Option<String>,
    baseline: Option<&str>,
    pins: &[ScriptPin],
) -> bool {
    let Some(filtered) = filtered else {
        return false;
    };
    if pins.iter().any(|p| p.path == rel && p.blob == filtered) {
        return true;
    }
    match baseline {
        Some(base) if base == filtered => true,
        Some(base) => raw().is_some_and(|r| r == base),
        None => false,
    }
}

/// A3's `KnownRun`: answers from held bytes, keeping each handle for the caller (A3 S1, S2).
pub struct Predicate<'a> {
    workspace: String,
    hasher: Option<&'a dyn Hasher>,
    pins: &'a [ScriptPin],
    seams: &'a AutoSeams,
    files: Mutex<Vec<RunFile>>,
}

impl std::fmt::Debug for Predicate<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Predicate")
            .field("workspace", &self.workspace)
            .finish_non_exhaustive()
    }
}

impl<'a> Predicate<'a> {
    /// A predicate for one verdict; `hasher` is `None` when the chat has no clone, so nothing is known.
    #[must_use]
    pub fn new(
        workspace: &str,
        hasher: Option<&'a dyn Hasher>,
        pins: &'a [ScriptPin],
        seams: &'a AutoSeams,
    ) -> Self {
        Self {
            workspace: workspace.to_owned(),
            hasher,
            pins,
            seams,
            files: Mutex::new(Vec::new()),
        }
    }

    fn filtered_of(&self, rel: &str, bytes: &[u8]) -> Option<String> {
        if let Some(table) = &self.seams.hashes {
            return table(rel).map(|(f, _)| f);
        }
        self.hasher?.filtered(rel, bytes)
    }

    fn raw_of(&self, rel: &str, bytes: &[u8]) -> Option<String> {
        if let Some(table) = &self.seams.hashes {
            return table(rel).map(|(_, r)| r);
        }
        self.hasher?.raw(bytes)
    }

    /// Checks one file as S1 and S2 say.
    #[must_use]
    pub fn check(&self, path: &str) -> RunFile {
        let rel = relative(path, &self.workspace);
        let state = hold_file(path, self.seams);
        let mut file = RunFile {
            path: path.to_owned(),
            rel,
            state,
            filtered: None,
            known: false,
        };
        let (Some(rel), Some(bytes)) = (file.rel.clone(), file.bytes().map(<[u8]>::to_vec)) else {
            return file;
        };
        file.filtered = self.filtered_of(&rel, &bytes);
        if file.is_held() {
            let baseline = self.hasher.and_then(|h| h.baseline(&rel));
            file.known = is_known(
                &rel,
                file.filtered.as_deref(),
                || self.raw_of(&rel, &bytes),
                baseline.as_deref(),
                self.pins,
            );
        }
        file
    }

    /// The files checked so far, with their handles.
    #[must_use]
    pub fn into_files(self) -> Vec<RunFile> {
        self.files
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl KnownRun for Predicate<'_> {
    fn known(&self, path: &str) -> bool {
        let mut files = self
            .files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(f) = files.iter().find(|f| f.path.eq_ignore_ascii_case(path)) {
            return f.known;
        }
        let file = self.check(path);
        let known = file.known;
        files.push(file);
        known
    }
}

/// P1.4 R1's binary test, or not valid UTF-8, or over 10 MiB (A3 S6).
#[must_use]
pub fn is_binary(bytes: &[u8]) -> bool {
    bytes.len() > MAX_TEXT
        || bytes[..bytes.len().min(8 * 1024)].contains(&0)
        || std::str::from_utf8(bytes).is_err()
}

fn split_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    if text.ends_with('\n') || text.is_empty() {
        lines.pop();
    }
    lines
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Same,
    Add,
    Del,
}

fn line_ops<'t>(old: &[&'t str], new: &[&'t str]) -> Vec<(Op, &'t str)> {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..]
        .iter()
        .rev()
        .zip(new[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (a, b) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    let mut ops: Vec<(Op, &str)> = old[..head].iter().map(|l| (Op::Same, *l)).collect();
    if a.len().saturating_mul(b.len()) > MAX_DIFF_CELLS {
        ops.extend(a.iter().map(|l| (Op::Del, *l)));
        ops.extend(b.iter().map(|l| (Op::Add, *l)));
    } else {
        let width = b.len() + 1;
        let mut lcs = vec![0u32; (a.len() + 1) * width];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                lcs[i * width + j] = if a[i] == b[j] {
                    lcs[(i + 1) * width + j + 1] + 1
                } else {
                    lcs[(i + 1) * width + j].max(lcs[i * width + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            if i < a.len() && j < b.len() && a[i] == b[j] {
                ops.push((Op::Same, a[i]));
                i += 1;
                j += 1;
            } else if j < b.len()
                && (i == a.len() || lcs[i * width + j + 1] >= lcs[(i + 1) * width + j])
            {
                ops.push((Op::Add, b[j]));
                j += 1;
            } else {
                ops.push((Op::Del, a[i]));
                i += 1;
            }
        }
    }
    ops.extend(old[old.len() - tail..].iter().map(|l| (Op::Same, *l)));
    ops
}

/// The diff of two texts as S6's entries, removed lines before added ones in each run, with 3 context lines and unchanged runs as `skip`, before the cut.
#[must_use]
pub fn diff_entries(old: &str, new: &str) -> Vec<DiffEntry> {
    let (old, new) = (split_lines(old), split_lines(new));
    let ops = line_ops(&old, &new);
    let changed: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter(|(_, (op, _))| *op != Op::Same)
        .map(|(i, _)| i)
        .collect();
    let near = |i: usize| changed.iter().any(|&c| i.abs_diff(c) <= CONTEXT);
    let mut out = Vec::new();
    let mut skipped: u32 = 0;
    for (i, (op, text)) in ops.iter().enumerate() {
        if *op == Op::Same && !near(i) {
            skipped += 1;
            continue;
        }
        if skipped > 0 {
            out.push(DiffEntry::Skip { count: skipped });
            skipped = 0;
        }
        let text = (*text).to_owned();
        out.push(match op {
            Op::Same => DiffEntry::Same { text },
            Op::Add => DiffEntry::Add { text },
            Op::Del => DiffEntry::Del { text },
        });
    }
    if skipped > 0 {
        out.push(DiffEntry::Skip { count: skipped });
    }
    order_runs(&mut out, |entry| matches!(entry, DiffEntry::Add { .. }));
    out
}

/// Puts the entries that are `last` after the others in each run of changed lines (S6).
fn order_runs(entries: &mut [DiffEntry], last: fn(&DiffEntry) -> bool) {
    let kept = |entry: &DiffEntry| matches!(entry, DiffEntry::Same { .. } | DiffEntry::Skip { .. });
    for run in entries.split_mut(kept) {
        run.sort_by_key(last);
    }
}

fn text_len(entry: &DiffEntry) -> usize {
    match entry {
        DiffEntry::Same { text } | DiffEntry::Add { text } | DiffEntry::Del { text } => text.len(),
        DiffEntry::Skip { .. } => 0,
    }
}

fn cut_text(text: &str, budget: usize) -> (String, bool) {
    if text.len() <= budget {
        return (text.to_owned(), false);
    }
    let mut end = budget;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), true)
}

/// S6's cut of a diff: at most 400 entries and 32 KiB of text; a cut may end inside a line, and keeps what will run by putting added lines first.
#[must_use]
pub fn cut_diff(mut entries: Vec<DiffEntry>) -> (Vec<DiffEntry>, bool) {
    if entries.len() <= VIEW_LINES && entries.iter().map(text_len).sum::<usize>() <= VIEW_BYTES {
        return (entries, false);
    }
    order_runs(&mut entries, |entry| matches!(entry, DiffEntry::Del { .. }));
    let mut out = Vec::new();
    let mut bytes = 0usize;
    for entry in entries {
        if out.len() == VIEW_LINES {
            return (out, true);
        }
        let len = text_len(&entry);
        if bytes + len > VIEW_BYTES {
            let room = VIEW_BYTES - bytes;
            let shorten = |text: &str| cut_text(text, room).0;
            out.push(match entry {
                DiffEntry::Same { text } => DiffEntry::Same {
                    text: shorten(&text),
                },
                DiffEntry::Add { text } => DiffEntry::Add {
                    text: shorten(&text),
                },
                DiffEntry::Del { text } => DiffEntry::Del {
                    text: shorten(&text),
                },
                skip @ DiffEntry::Skip { .. } => skip,
            });
            return (out, true);
        }
        bytes += len;
        out.push(entry);
    }
    (out, true)
}

/// S6's cut of whole text: at most 400 lines and 32 KiB.
#[must_use]
pub fn cut_content(text: &str) -> (String, bool) {
    let mut end = text.len();
    let mut cut = false;
    if let Some((i, _)) = text.match_indices('\n').nth(VIEW_LINES - 1)
        && i + 1 < text.len()
    {
        end = i + 1;
        cut = true;
    }
    let (kept, by_bytes) = cut_text(&text[..end], VIEW_BYTES);
    (kept, cut || by_bytes)
}

/// What a view diffs against: the newest pin of the path, else the baseline blob (A3 S6).
pub struct ViewSources<'a> {
    /// The chat's pins, oldest first.
    pub pins: &'a [ScriptPin],
    /// Reads a kept copy by blob id (S7).
    pub copy: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    /// The clone's git, when there is one.
    pub hasher: Option<&'a dyn Hasher>,
}

/// The prompt's view of one run file (A3 S6).
#[must_use]
pub fn view(file: &RunFile, sources: &ViewSources<'_>) -> ScriptView {
    let mut view = ScriptView {
        path: file.path.clone(),
        ..ScriptView::default()
    };
    if let Some(kind) = file.unheld() {
        view.unheld = Some(kind);
        return view;
    }
    let Some(bytes) = file.bytes() else {
        view.unheld = Some(Unheld::Missing);
        return view;
    };
    view.size = Some(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    view.hash.clone_from(&file.filtered);
    view.truncated = Some(false);
    if is_binary(bytes) {
        view.binary = Some(true);
        return view;
    }
    view.binary = Some(false);
    let text = String::from_utf8_lossy(bytes);
    view.lines = Some(u64::try_from(split_lines(&text).len()).unwrap_or(u64::MAX));
    let pinned = file.rel.as_deref().and_then(|rel| {
        sources
            .pins
            .iter()
            .rev()
            .find(|p| p.path == rel)
            .and_then(|p| (sources.copy)(&p.blob))
    });
    let (old, against) = if let Some(old) = pinned {
        (Some(old), Some(DiffAgainst::Pin))
    } else {
        let base = file.rel.as_deref().and_then(|rel| {
            let hasher = sources.hasher?;
            let blob = hasher.baseline(rel)?;
            hasher.blob_text(&blob)
        });
        let against = base.as_ref().map(|_| DiffAgainst::Baseline);
        (base, against)
    };
    if let Some(old) = old {
        let old = String::from_utf8_lossy(&old);
        let (entries, cut) = cut_diff(diff_entries(&old, &text));
        view.diff = Some(entries);
        view.diff_against = against;
        view.truncated = Some(cut);
    } else {
        let (content, cut) = cut_content(&text);
        view.content = Some(content);
        view.truncated = Some(cut);
    }
    view
}

/// The bytes to keep for a text script shown on a prompt, with the blob id they're kept under (A3 S7).
#[must_use]
pub fn copy_of(file: &RunFile) -> Option<(&str, &[u8])> {
    let bytes = file.bytes()?;
    let blob = file.filtered.as_deref()?;
    (!is_binary(bytes)).then_some((blob, bytes))
}

/// S5's pins for an allow: each held file inside the workspace with its filtered blob.
#[must_use]
pub fn pins_of(files: &[RunFile]) -> Vec<ScriptPin> {
    files
        .iter()
        .filter(|f| f.is_held())
        .filter_map(|f| {
            Some(ScriptPin {
                path: f.rel.clone()?,
                blob: f.filtered.clone()?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_inside_only() {
        assert_eq!(relative(r"C:\w\a\b.sh", r"C:\W").as_deref(), Some("a/b.sh"));
        assert_eq!(relative(r"C:\wx\b.sh", r"C:\w"), None);
        assert_eq!(relative(r"C:\w", r"C:\w"), None);
        assert_eq!(
            relative("C:\\İw\\İ\\b.sh", "c:/i\u{307}w").as_deref(),
            Some("İ/b.sh")
        );
        assert_eq!(relative("C:\\İ\\b.sh", "C:\\X"), None);
    }

    #[test]
    fn diffs_ignore_line_endings_and_skip() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\n";
        let new = "a\r\nb\r\nc\r\nd\r\nX\r\nf\r\ng\r\nh\r\n";
        let d = diff_entries(old, new);
        assert_eq!(d.first(), Some(&DiffEntry::Skip { count: 1 }));
        assert!(d.contains(&DiffEntry::Del { text: "e".into() }));
        assert!(d.contains(&DiffEntry::Add { text: "X".into() }));
        assert!(
            diff_entries("a\n", "a\r\n")
                .iter()
                .all(|e| matches!(e, DiffEntry::Same { .. } | DiffEntry::Skip { .. }))
        );
    }

    #[test]
    fn cuts() {
        let long = "x\n".repeat(1000);
        let (kept, cut) = cut_content(&long);
        assert!(cut);
        assert_eq!(kept.lines().count(), VIEW_LINES);
        let wide = "x".repeat(40 * 1024);
        let (kept, cut) = cut_content(&wide);
        assert!(cut);
        assert_eq!(kept.len(), VIEW_BYTES);
    }

    #[test]
    fn known_rules() {
        let pins = [ScriptPin {
            path: "a.sh".into(),
            blob: "p".into(),
        }];
        assert!(is_known("a.sh", Some("p"), || None, None, &pins));
        assert!(is_known("a.sh", Some("b"), || None, Some("b"), &[]));
        assert!(is_known(
            "a.sh",
            Some("f"),
            || Some("b".into()),
            Some("b"),
            &[]
        ));
        assert!(!is_known(
            "a.sh",
            Some("f"),
            || Some("r".into()),
            None,
            &pins
        ));
    }
}
