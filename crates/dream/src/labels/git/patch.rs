//! Git's answers, read by their exact form, so that no file content can pose as one (V2.5 D2 GE3).

use svapna_store::git::history::Oid;

/// An answer that isn't in the form svapna asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Odd;

/// Lines taken out and lines put in their place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk<L> {
    /// The lines taken out, without their line ends.
    pub removed: Vec<L>,
    /// The lines put there.
    pub added: Vec<L>,
}

/// What happened to one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange<'a> {
    /// Its path in the repo.
    pub path: Vec<u8>,
    /// Whether it wasn't there before.
    pub created: bool,
    /// Its hunks; none for a binary file.
    pub hunks: Vec<Hunk<&'a [u8]>>,
}

/// One commit of a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit<'a> {
    /// Its id.
    pub id: Oid,
    /// When it was committed, in seconds since 1970.
    pub at: u64,
    /// What it changed.
    pub files: Vec<FileChange<'a>>,
}

/// The answer to G1.
/// # Errors
/// [`Odd`].
pub fn change(answer: &[u8]) -> Result<Vec<FileChange<'_>>, Odd> {
    let mut reader = Reader { rest: answer };
    let files = reader.files()?;
    if reader.rest.is_empty() {
        Ok(files)
    } else {
        Err(Odd)
    }
}

/// The answers to G4 and G5, one commit at a time.
pub fn commits(answer: &[u8]) -> impl Iterator<Item = Result<Commit<'_>, Odd>> {
    let mut reader = Reader { rest: answer };
    std::iter::from_fn(move || {
        if reader.rest.is_empty() {
            return None;
        }
        let commit = reader.commit();
        if commit.is_err() {
            reader.rest = &[];
        }
        Some(commit)
    })
}

const FILE: &[u8] = b"diff --git ";
const CREATED: &[u8] = b"new file mode ";
const HEADERS: [&[u8]; 5] = [
    b"old mode ",
    b"new mode ",
    b"deleted file mode ",
    CREATED,
    b"index ",
];
const NO_LINE_END: &[u8] = b"\\ ";

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// The next line without its end; a last line without one is cut off.
    fn line(&mut self) -> Result<&'a [u8], Odd> {
        let end = self.rest.iter().position(|b| *b == b'\n').ok_or(Odd)?;
        let line = &self.rest[..end];
        self.rest = &self.rest[end + 1..];
        Ok(line)
    }

    fn commit(&mut self) -> Result<Commit<'a>, Odd> {
        let line = self.line()?.strip_prefix(b"\0").ok_or(Odd)?;
        let line = std::str::from_utf8(line).map_err(|_| Odd)?;
        let (id, at) = line.split_once(' ').ok_or(Odd)?;
        let id = Oid::parse(id).ok_or(Odd)?;
        let at = at.parse().map_err(|_| Odd)?;
        if self.rest.starts_with(b"\n") {
            self.line()?;
        }
        Ok(Commit {
            id,
            at,
            files: self.files()?,
        })
    }

    fn files(&mut self) -> Result<Vec<FileChange<'a>>, Odd> {
        let mut files = Vec::new();
        while self.rest.starts_with(FILE) {
            files.push(self.file()?);
        }
        if self.rest.is_empty() || self.rest.starts_with(b"\0") {
            Ok(files)
        } else {
            Err(Odd)
        }
    }

    fn file(&mut self) -> Result<FileChange<'a>, Odd> {
        let names = self.line()?.strip_prefix(FILE).ok_or(Odd)?;
        let path = one_path(names).ok_or(Odd)?;
        let mut created = false;
        while HEADERS.iter().any(|header| self.rest.starts_with(header)) {
            created |= self.line()?.starts_with(CREATED);
        }
        let mut hunks = Vec::new();
        if self.rest.starts_with(b"--- ") {
            for (mark, side) in [(b"--- ", b"a/"), (b"+++ ", b"b/")] {
                let name = self.line()?.strip_prefix(mark).ok_or(Odd)?;
                if name != b"/dev/null" && !is_named(name, side, &path) {
                    return Err(Odd);
                }
            }
            while self.rest.starts_with(b"@@ ") {
                hunks.push(self.hunk()?);
            }
            if hunks.is_empty() {
                return Err(Odd);
            }
        }
        let is_binary = |hunk: &Hunk<&[u8]>| {
            let mut lines = hunk.removed.iter().chain(&hunk.added);
            lines.any(|line| line.contains(&0))
        };
        if hunks.iter().any(is_binary) {
            hunks.clear();
        }
        Ok(FileChange {
            path,
            created,
            hunks,
        })
    }

    fn hunk(&mut self) -> Result<Hunk<&'a [u8]>, Odd> {
        let (removed, added) = lengths(self.line()?).ok_or(Odd)?;
        Ok(Hunk {
            removed: self.side(b"-", removed)?,
            added: self.side(b"+", added)?,
        })
    }

    fn side(&mut self, mark: &[u8], count: usize) -> Result<Vec<&'a [u8]>, Odd> {
        let mut lines = Vec::new();
        for _ in 0..count {
            lines.push(self.line()?.strip_prefix(mark).ok_or(Odd)?);
        }
        if count > 0 && self.rest.starts_with(NO_LINE_END) {
            self.line()?;
        }
        Ok(lines)
    }
}

/// The two line counts of `@@ -a[,b] +c[,d] @@`.
fn lengths(line: &[u8]) -> Option<(usize, usize)> {
    let mut parts = line.strip_prefix(b"@@ -")?.splitn(3, |b| *b == b' ');
    let removed = length(parts.next()?)?;
    let added = length(parts.next()?.strip_prefix(b"+")?)?;
    parts.next()?.starts_with(b"@@").then_some((removed, added))
}

fn length(range: &[u8]) -> Option<usize> {
    let range = std::str::from_utf8(range).ok()?;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    match range.split_once(',') {
        Some((start, count)) if digits(start) && digits(count) => count.parse().ok(),
        None if digits(range) => Some(1),
        _ => None,
    }
}

/// The path of `a/<path> b/<path>`, whose halves name the same file since renames are off.
fn one_path(names: &[u8]) -> Option<Vec<u8>> {
    if names.starts_with(b"\"") {
        let (first, rest) = quoted(names)?;
        let (second, rest) = quoted(rest.strip_prefix(b" ")?)?;
        let path = first.strip_prefix(b"a/")?;
        return (rest.is_empty() && second.strip_prefix(b"b/")? == path).then(|| path.to_vec());
    }
    let (first, second) = names.split_at_checked(names.len() / 2)?;
    let path = first.strip_prefix(b"a/")?;
    (second.strip_prefix(b" b/")? == path).then(|| path.to_vec())
}

/// Whether a `---` or `+++` line names `path`; git ends the line with a tab when the path has a space.
fn is_named(name: &[u8], side: &[u8], path: &[u8]) -> bool {
    let name = name.strip_suffix(b"\t").unwrap_or(name);
    if !name.starts_with(b"\"") {
        return name.strip_prefix(side) == Some(path);
    }
    quoted(name)
        .is_some_and(|(name, rest)| rest.is_empty() && name.strip_prefix(side) == Some(path))
}

/// Git's quoted form of a path, and what follows it.
fn quoted(text: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let mut rest = text.strip_prefix(b"\"")?;
    let mut out = Vec::new();
    loop {
        let (first, after) = rest.split_first()?;
        rest = after;
        match first {
            b'"' => return Some((out, rest)),
            b'\\' => {
                let (escape, after) = rest.split_first()?;
                rest = after;
                out.push(match escape {
                    b'a' => 7,
                    b'b' => 8,
                    b't' => b'\t',
                    b'n' => b'\n',
                    b'v' => 11,
                    b'f' => 12,
                    b'r' => b'\r',
                    b'"' | b'\\' => *escape,
                    b'0'..=b'3' => {
                        let (more, after) = rest.split_at_checked(2)?;
                        rest = after;
                        let octal = [*escape, more[0], more[1]];
                        let octal = std::str::from_utf8(&octal).ok()?;
                        u8::from_str_radix(octal, 8).ok()?
                    }
                    _ => return None,
                });
            }
            byte => out.push(*byte),
        }
    }
}
